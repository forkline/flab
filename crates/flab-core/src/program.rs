//! Writes a program that a test runs a moment later. A child writes it, so that this process never
//! has it open for writing. A child that another test starts at that moment would else keep it open
//! until its `exec`, and the program wouldn't start: “Text file busy”.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// The program at `path` with this text, which its owner can change and all can run.
pub fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut shell = Command::new("/bin/sh")
        .args(["-c", r#"cat >"$0" && chmod 755 "$0""#])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    // Dropped at once, which is where `cat` stops.
    let stdin = shell.stdin.take().unwrap().write_all(text.as_bytes());
    stdin.unwrap();
    assert!(shell.wait().unwrap().success(), "{}", path.display());
}
