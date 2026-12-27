//! The file that keeps what the app and its Flab print. It has a largest size, because a page can
//! make WebKit complain as often as it likes.

use std::fs::File;
use std::io::{self, BufRead, BufReader, PipeWriter, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

const LARGEST: usize = 1024 * 1024;

#[derive(Clone)]
pub struct Log(Arc<Mutex<Inner>>);

struct Inner {
    file: File,
    left: usize,
}

impl Log {
    /// Adds to the file. `flab` begins a new one for each start of the app.
    pub fn open(path: &Path) -> io::Result<Self> {
        use std::os::unix::fs::OpenOptionsExt as _;
        let mut options = File::options();
        let file = options.create(true).append(true).mode(0o600).open(path)?;
        Ok(Self(Arc::new(Mutex::new(Inner {
            file,
            left: LARGEST,
        }))))
    }

    pub fn say(&self, line: &str) {
        self.write(format!("{line}\n").as_bytes());
    }

    fn write(&self, line: &[u8]) {
        let mut inner = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if inner.left == 0 {
            return;
        }
        // Nothing can be done if the disk is full.
        if line.len() > inner.left {
            inner.left = 0;
            let _ = inner
                .file
                .write_all(b"The log is full. What comes after this is left out.\n");
            return;
        }
        inner.left -= line.len();
        let _ = inner.file.write_all(line);
    }

    /// Something for a program to write into. The thread ends when nobody can write any more, and
    /// gives back the last line.
    pub fn pipe(&self) -> io::Result<(PipeWriter, JoinHandle<String>)> {
        let (reader, writer) = io::pipe()?;
        let log = self.clone();
        let copying = thread::spawn(move || {
            let mut last = String::new();
            let mut reader = BufReader::new(reader);
            let mut line = Vec::new();
            while let Ok(1..) = {
                line.clear();
                io::Read::take(&mut reader, 64 * 1024).read_until(b'\n', &mut line)
            } {
                log.write(&line);
                let text = String::from_utf8_lossy(&line);
                if !text.trim().is_empty() {
                    last = text.trim().to_owned();
                }
            }
            last
        });
        Ok((writer, copying))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_keeps_what_is_written_up_to_a_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("log");
        let log = Log::open(&path).unwrap();
        let (mut writer, copying) = log.pipe().unwrap();
        writer.write_all(b"first\nError: the port\n\n").unwrap();
        drop(writer);
        assert_eq!(copying.join().unwrap(), "Error: the port");

        let (mut writer, copying) = log.pipe().unwrap();
        let line = [&[b'x'; 999][..], b"\n"].concat();
        for _ in 0..3000 {
            writer.write_all(&line).unwrap();
        }
        drop(writer);
        copying.join().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("first\nError: the port\n"));
        assert!(text.len() < LARGEST + 100, "{}", text.len());
        assert!(text.ends_with("is left out.\n"));
    }
}
