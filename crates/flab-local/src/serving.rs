//! Which ports Flab is served on, so that `flab`, `flab open` and the app find a running one.
//!
//! Each server has a file in `serving/` with its port, and holds a lock on it. The system releases
//! the lock however the server ends. A file without a lock is a leftover.

use std::fs::{self, File, TryLockError};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const FOLDER: &str = "serving";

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

/// `name` is one that was never used before.
pub fn announce(data: &Path, name: &str, port: u16) -> io::Result<Serving> {
    let dir = data.join(FOLDER);
    fs::create_dir_all(&dir)?;
    let path = dir.join(name);
    // It gets its name once it is complete and locked, so nobody takes it for a leftover.
    let mut file = tempfile::NamedTempFile::new_in(&dir)?;
    file.as_file().lock()?;
    write!(file, "{port}")?;
    let lock = file.persist(&path).map_err(|error| error.error)?;
    Ok(Serving { path, _lock: lock })
}

/// The ports of every running Flab (`flab` or `flab serve`) that uses this data folder, in order.
pub fn ports(data: &Path) -> io::Result<Vec<u16>> {
    let mut ports: Vec<_> = running(data)?.into_iter().map(|(port, _)| port).collect();
    ports.sort_unstable();
    Ok(ports)
}

/// A Flab that ran when somebody looked. Another one that comes to its port later isn't it.
pub struct Running(File);

impl Running {
    /// Returns once it has ended, however it ended.
    pub fn wait(&self) -> io::Result<()> {
        self.0.lock_shared()
    }
}

/// The Flab on this port, if there is one.
pub fn on_port(data: &Path, port: u16) -> io::Result<Option<Running>> {
    let running = running(data)?;
    let on_port = running.into_iter().find(|(its, _)| *its == port);
    Ok(on_port.map(|(_, file)| Running(file)))
}

fn running(data: &Path) -> io::Result<Vec<(u16, File)>> {
    let mut running = Vec::new();
    for entry in fs::read_dir(data.join(FOLDER)).into_iter().flatten() {
        let path = entry?.path();
        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        let Some(mut file) = File::open(&path).ok().filter(|_| !hidden) else {
            continue;
        };
        match file.try_lock_shared() {
            // Names aren't used twice, so this can't remove the file of another server.
            Ok(()) => drop(fs::remove_file(&path)),
            Err(TryLockError::Error(error)) => return Err(error),
            Err(TryLockError::WouldBlock) => {
                let mut port = String::new();
                file.read_to_string(&mut port)?;
                running.extend(port.parse().map(|port| (port, file)));
            }
        }
    }
    Ok(running)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn waiting_ends_with_the_server_and_a_leftover_is_nobody() {
        let data = tempfile::tempdir().unwrap();
        fs::create_dir(data.path().join(FOLDER)).unwrap();
        fs::write(data.path().join(FOLDER).join("old"), "7000").unwrap();
        assert!(on_port(data.path(), 7000).unwrap().is_none());

        let serving = announce(data.path(), "one", 7001).unwrap();
        assert_eq!(ports(data.path()).unwrap(), [7001]);
        let running = on_port(data.path(), 7001).unwrap().unwrap();
        let waiting = std::thread::spawn(move || running.wait());
        std::thread::sleep(Duration::from_millis(100));
        assert!(!waiting.is_finished());
        drop(serving);
        waiting.join().unwrap().unwrap();
        assert!(ports(data.path()).unwrap().is_empty());
    }
}
