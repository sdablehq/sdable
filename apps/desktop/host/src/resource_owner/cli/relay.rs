//! A short-lived Bundle command must not own the long-lived Web server.
//! Only the desktop that issued a single-use pipe can launch this ticket.
use super::{ErrorInput, Request, ResourceTicket, execute_bytes};
use serde_json::Value;
use std::{
    fs::OpenOptions,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::windows::named_pipe::{NamedPipeServer, ServerOptions},
};

const ENV: &str = "SDABLE_PREVIEW_LAUNCH_PIPE";
const PREFIX: &str = r"\\.\pipe\sdable-preview-";
const MAX: usize = 1024 * 1024;

pub(crate) struct LaunchRelay {
    pipe: NamedPipeServer,
    ticket: ResourceTicket,
    node: PathBuf,
}

impl LaunchRelay {
    pub(crate) fn setup(
        command: &mut Command,
        request: &Value,
        node: &Path,
    ) -> Result<Option<Self>, ErrorInput> {
        command.env_remove(ENV);
        if !matches!(request["bundleId"].as_str(), Some("web" | "tauri")) || request["action"] != "start" {
            return Ok(None);
        }
        let ticket = serde_json::from_value(request["resourceContext"]["resourceTicket"].clone())
            .map_err(ErrorInput::from)?;
        let id = uuid::Uuid::new_v4().simple().to_string();
        let pipe = ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .max_instances(1)
            .create(format!("{PREFIX}{id}"))?;
        command.env(ENV, id);
        Ok(Some(Self {
            pipe,
            ticket,
            node: node.canonicalize()?,
        }))
    }

    pub(crate) async fn serve(mut self) -> io::Result<()> {
        self.pipe.connect().await?;
        #[cfg(all(debug_assertions, feature = "service-contract-test-support"))]
        eprintln!("Web relay connected");
        tokio::time::timeout(Duration::from_secs(8), self.exchange())
            .await
            .map_err(|_| io::ErrorKind::TimedOut)?
    }

    async fn exchange(&mut self) -> io::Result<()> {
        let size = self.pipe.read_u32_le().await? as usize;
        if size == 0 || size > MAX {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut bytes = vec![0; size];
        self.pipe.read_exact(&mut bytes).await?;
        let request: Request = serde_json::from_slice(&bytes)?;
        if request.action != "spawnProcess" || request.ticket.as_ref() != Some(&self.ticket) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let argv: Vec<String> =
            serde_json::from_str(request.command.as_deref().unwrap_or_default())?;
        let program = Path::new(argv.first().ok_or(io::ErrorKind::InvalidData)?);
        if !program.is_absolute() || program.canonicalize()? != self.node {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        // Registration must finish or roll back before the Bundle lease is released.
        #[cfg(all(debug_assertions, feature = "service-contract-test-support"))]
        eprintln!("Web relay registering");
        let result = execute_bytes(&bytes).ok();
        #[cfg(all(debug_assertions, feature = "service-contract-test-support"))]
        eprintln!("Web relay registered={}", result.is_some());
        let response = serde_json::to_vec(&result)?;
        self.pipe.write_u32_le(response.len() as u32).await?;
        self.pipe.write_all(&response).await?;
        // Wait for client acknowledgement before closing the server handle.
        self.pipe.read_u8().await?;
        Ok(())
    }
}

pub(super) fn forward(bytes: &[u8]) -> Option<Result<Value, ErrorInput>> {
    let id = std::env::var_os(ENV)?;
    if serde_json::from_slice::<Value>(bytes).ok()?["action"] != "spawnProcess" {
        return None;
    }
    Some((|| {
        let id = id
            .to_str()
            .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or("Invalid Preview launch channel")?;
        let mut pipe = OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!("{PREFIX}{id}"))?;
        pipe.write_all(&(bytes.len() as u32).to_le_bytes())?;
        pipe.write_all(bytes)?;
        let mut header = [0; 4];
        pipe.read_exact(&mut header)?;
        let size = u32::from_le_bytes(header) as usize;
        if size == 0 || size > MAX {
            return Err("Invalid Preview launch response".into());
        }
        let mut response = vec![0; size];
        pipe.read_exact(&mut response)?;
        pipe.write_all(&[1])?;
        serde_json::from_slice::<Option<Value>>(&response)
            .map_err(ErrorInput::from)?
            .ok_or_else(|| "Desktop rejected Preview launch".into())
    })())
}
