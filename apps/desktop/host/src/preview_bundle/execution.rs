use super::*;
use std::ffi::OsString;
impl PreviewBundleRegistry {
    pub(crate) async fn service_command(
        &self,
        program: &Path,
        args: &[OsString],
        _workspace: Option<&Path>,
        _cleanup: bool,
    ) -> Result<Command, ErrorInput> {
        let mut command = Command::new(program);
        command.args(args);
        Ok(command)
    }
}

#[cfg(test)]
mod tests;
