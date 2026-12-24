use super::monotonic_ns;
use std::{
    io::{self, Write},
    time::{Duration, Instant},
};
pub(super) struct Progress<'a> {
    count: u64,
    last_ns: Option<u64>,
    published: Instant,
    output: &'a mut dyn Write,
}
impl<'a> Progress<'a> {
    pub(super) fn new(output: &'a mut dyn Write) -> Self {
        Self {
            count: 0,
            last_ns: None,
            published: Instant::now(),
            output,
        }
    }
    pub(super) fn removed(&mut self) -> io::Result<()> {
        self.count += 1;
        self.last_ns = Some(monotonic_ns()?);
        if self.published.elapsed() >= Duration::from_millis(250) {
            self.publish()?;
        }
        Ok(())
    }
    pub(super) fn publish(&mut self) -> io::Result<()> {
        if let Some(time) = self.last_ns {
            let frame = format!(
                "{{\"successful_deletions\":{},\"last_success_monotonic_ns\":{time}}}\n",
                self.count
            );
            match self.output.write(frame.as_bytes()) {
                Ok(n) if n == frame.len() => (),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => (),
                Ok(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::WriteZero,
                        "partial cleanup sample",
                    ));
                }
                Err(error) => return Err(error),
            }
            self.published = Instant::now();
        }
        Ok(())
    }
}
