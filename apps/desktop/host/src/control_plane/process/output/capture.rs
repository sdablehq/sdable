use super::{ErrorInput, ErrorScope, TaskLifetime, tasks};
use tokio::{
    fs::File,
    io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufWriter},
    sync::oneshot,
};

const MEMORY_BYTES: usize = 256 * 1024;

pub(super) enum OutputUse {
    Result,
    Diagnostic,
}

pub(super) struct CapturedOutput {
    prefix: Vec<u8>,
    spool: Option<File>,
}

impl CapturedOutput {
    pub(super) fn empty() -> Self {
        Self {
            prefix: Vec::new(),
            spool: None,
        }
    }
    pub(super) async fn receive(mut self, purpose: OutputUse) -> Result<Vec<u8>, ErrorInput> {
        match (purpose, self.spool.take()) {
            (OutputUse::Result, Some(mut file)) => {
                self.prefix.clear();
                file.rewind().await?;
                file.read_to_end(&mut self.prefix).await?;
            }
            (OutputUse::Diagnostic, Some(_)) => {
                self.prefix
                    .extend_from_slice(b"\n[output truncated by Sdable]\n");
            }
            (_, None) => {}
        }
        Ok(self.prefix)
    }
}

pub(super) async fn read_output(
    mut reader: impl AsyncRead + Unpin,
) -> Result<CapturedOutput, ErrorInput> {
    let mut prefix = Vec::with_capacity(8 * 1024);
    let mut spool: Option<BufWriter<File>> = None;
    let mut buffer = [0_u8; 16 * 1024];
    loop {
        let read = reader.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        if spool.is_none() && prefix.len() + read > MEMORY_BYTES {
            let mut file = BufWriter::with_capacity(64 * 1024, temporary_file().await?);
            file.write_all(&prefix).await?;
            spool = Some(file);
        }
        if let Some(file) = spool.as_mut() {
            file.write_all(&buffer[..read]).await?;
        }
        let keep = (MEMORY_BYTES - prefix.len()).min(read);
        prefix.extend_from_slice(&buffer[..keep]);
    }
    let spool = match spool {
        Some(mut file) => {
            file.flush().await?;
            Some(file.into_inner())
        }
        None => None,
    };
    Ok(CapturedOutput { prefix, spool })
}

async fn temporary_file() -> Result<File, ErrorInput> {
    let (sender, receiver) = oneshot::channel();
    if let Err(rejected) = tasks::try_submit_blocking(
        "processOutputSpool",
        TaskLifetime::Shutdown,
        || tasks::outcome(tempfile::tempfile().map_err(ErrorInput::from)),
        move |outcome| async move {
            let result = outcome.map_err(ErrorInput::from).and_then(|result| result);
            if let Err(Err(error)) = sender.send(result) {
                tasks::report(ErrorScope::named("processTaskFailed").capture(error));
            }
            Ok(())
        },
    ) {
        return Err(rejected.error.into());
    }
    let file = receiver.await.map_err(|_| {
        ErrorScope::named("hostTaskSupervisionFailed")
            .message("process output spool creation settlement closed")
    })??;
    Ok(File::from_std(file))
}

#[cfg(test)]
mod tests;
