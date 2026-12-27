//! Which ports Flab is served on, so that `flab` and `flab open` find a running one.
//!
//! Each server has a file in `serving/` with its port, and holds a lock on it. The system releases
//! the lock however the server ends. A file without a lock is a leftover.

use std::fs::{self, File, TryLockError};
use std::io::{Read, Write};
use std::path::PathBuf;

use crate::error::at;
use crate::{Core, Result, new_id};

/// Others can find this server for as long as this lives.
pub struct Serving {
    path: PathBuf,
    _lock: File,
}

impl Drop for Serving {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

impl Core {
    pub fn announce(&self, port: u16) -> Result<Serving> {
        let dir = self.data().join("serving");
        fs::create_dir_all(&dir).map_err(at(&dir))?;
        let path = dir.join(new_id()?);
        // It gets its name once it is complete and locked, so nobody takes it for a leftover.
        let mut file = tempfile::NamedTempFile::new_in(&dir).map_err(at(&dir))?;
        file.as_file().lock().map_err(at(&path))?;
        write!(file, "{port}").map_err(at(&path))?;
        let lock = file
            .persist(&path)
            .map_err(|error| at(&path)(error.error))?;
        Ok(Serving { path, _lock: lock })
    }

    /// The ports of every running Flab (`flab` or `flab serve`) that uses this data folder, in order.
    pub fn ports(&self) -> Result<Vec<u16>> {
        let mut ports = Vec::new();
        for entry in fs::read_dir(self.data().join("serving"))
            .into_iter()
            .flatten()
        {
            let path = entry.map_err(at(self.data()))?.path();
            let hidden = path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with('.'));
            let Some(mut file) = File::open(&path).ok().filter(|_| !hidden) else {
                continue;
            };
            match file.try_lock_shared() {
                // Names aren't used twice, so this can't remove the file of another server.
                Ok(()) => drop(fs::remove_file(&path)),
                Err(TryLockError::Error(error)) => return Err(at(&path)(error)),
                Err(TryLockError::WouldBlock) => {
                    let mut port = String::new();
                    file.read_to_string(&mut port).map_err(at(&path))?;
                    ports.extend(port.parse::<u16>());
                }
            }
        }
        ports.sort_unstable();
        Ok(ports)
    }
}
