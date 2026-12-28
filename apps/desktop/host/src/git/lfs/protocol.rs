//! Git filter protocol v2. Never interpret the supplied pathname. Git owns
//! the checkout path and we only exchange bytes through stdin/stdout.
use super::objects::{filter, invalid};
use std::io::{self, Read, Write};
use std::path::Path;

fn length(input: &mut impl Read) -> io::Result<Option<usize>> {
    let mut header = [0; 4];
    if input.read(&mut header[..1])? == 0 {
        return Ok(None);
    }
    input.read_exact(&mut header[1..])?;
    let len = std::str::from_utf8(&header)
        .ok()
        .and_then(|s| usize::from_str_radix(s, 16).ok());
    match len {
        Some(0) => Ok(Some(0)),
        Some(n @ 5..=65520) => Ok(Some(n - 4)),
        _ => Err(invalid("Invalid filter packet length")),
    }
}

fn headers(input: &mut impl Read) -> io::Result<Option<Vec<Vec<u8>>>> {
    let mut lines = Vec::new();
    loop {
        match length(input)? {
            None if lines.is_empty() => return Ok(None),
            Some(0) => return Ok(Some(lines)),
            Some(n) if lines.len() < 16 => {
                let mut line = vec![0; n];
                input.read_exact(&mut line)?;
                if line.last() == Some(&b'\n') {
                    line.pop();
                }
                lines.push(line);
            }
            _ => return Err(invalid("Incomplete filter request")),
        }
    }
}

struct Body<'a, R>(&'a mut R, usize, bool);
impl<R: Read> Read for Body<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.2 || buf.is_empty() {
            return Ok(0);
        }
        if self.1 == 0 {
            self.1 = length(self.0)?.ok_or_else(|| invalid("Missing filter flush"))?;
            if self.1 == 0 {
                self.2 = true;
                return Ok(0);
            }
        }
        let n = buf.len().min(self.1);
        self.0.read_exact(&mut buf[..n])?;
        self.1 -= n;
        Ok(n)
    }
}

struct Response<'a, W>(&'a mut W, bool);
impl<W: Write> Response<'_, W> {
    fn start(&mut self) -> io::Result<()> {
        if !self.1 {
            self.0.write_all(b"0013status=success\n0000")?;
            self.1 = true;
        }
        Ok(())
    }
}
impl<W: Write> Write for Response<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        self.start()?;
        let n = buf.len().min(65516);
        write!(self.0, "{:04x}", n + 4)?;
        self.0.write_all(&buf[..n])?;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

pub(super) fn serve(
    mode: &str,
    store: &Path,
    mut input: impl Read,
    mut out: impl Write,
) -> io::Result<()> {
    let hello = headers(&mut input)?.ok_or_else(|| invalid("Missing filter handshake"))?;
    if hello.first().map(Vec::as_slice) != Some(b"git-filter-client")
        || !hello.iter().any(|v| v == b"version=2")
    {
        return Err(invalid("Unsupported filter protocol"));
    }
    out.write_all(b"0016git-filter-server\n000eversion=2\n0000")?;
    out.flush()?;
    let capabilities = headers(&mut input)?.ok_or_else(|| invalid("Missing capabilities"))?;
    for capability in [b"capability=clean\n".as_slice(), b"capability=smudge\n"] {
        if capabilities
            .iter()
            .any(|v| v == &capability[..capability.len() - 1])
        {
            write!(out, "{:04x}", capability.len() + 4)?;
            out.write_all(capability)?;
        }
    }
    out.write_all(b"0000")?;
    out.flush()?;
    while let Some(request) = headers(&mut input)? {
        let action = match request.first().map(Vec::as_slice) {
            Some(b"command=clean") => mode,
            Some(b"command=smudge") => "expand",
            _ => return Err(invalid("Invalid filter command")),
        };
        let mut body = Body(&mut input, 0, false);
        let mut result = Response(&mut out, false);
        match filter(action, store, &mut body, &mut result) {
            Ok(()) => {
                result.start()?;
                out.write_all(b"00000000")?;
            }
            Err(e) => {
                io::copy(&mut body, &mut io::sink())?;
                if result.1 {
                    out.write_all(b"0000")?;
                }
                out.write_all(b"0011status=error\n0000")?;
                eprintln!("Managed file conversion failed: {e}");
            }
        }
        out.flush()?;
    }
    Ok(())
}
