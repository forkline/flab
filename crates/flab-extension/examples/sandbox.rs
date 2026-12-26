//! For the tests: the process that `flab` starts for the code of an extension. With words, it locks
//! itself in the same way, and then tries what it shouldn't be able to do. After `compiling`, that is
//! the first lock around a component, and after `closed` both.

use std::fs::{self, File};
use std::io::{IoSliceMut, Read, Write};
use std::net::{TcpStream, UdpSocket};
use std::os::unix::net::UnixStream;
use std::process::Command;

use nix::sys::signal::kill;
use nix::sys::uio::{RemoteIoVec, process_vm_readv};
use nix::unistd::Pid;

fn main() {
    let words: Vec<_> = std::env::args().skip(1).collect();
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    match words[..] {
        [] => flab_extension::run_here(),
        [flab_extension::WASM] => flab_extension::run_wasm_here(),
        ["compiling", what, on] => attempt(Lock::Compiling, what, on),
        ["closed", what, on] => attempt(Lock::Closed, what, on),
        // A process can only be locked once, so this is one that can't be locked.
        ["without a lock"] => {
            flab_extension::lock().unwrap();
            flab_extension::run_here()
        }
        [what, on] => attempt(Lock::Engine, what, on),
        [what] => attempt(Lock::Engine, what, ""),
        _ => panic!("one thing at a time"),
    }
}

enum Lock {
    /// Around the engine for JavaScript.
    Engine,
    Compiling,
    Closed,
}

/// Says `did` if it worked. Otherwise it says why not, or never gets there.
fn attempt(lock: Lock, what: &str, on: &str) {
    let mut open = File::open("/proc/self/status").unwrap();
    let mut memory = memmap2::MmapMut::map_anon(4096).unwrap();
    memory[0] = 1;
    let bound = UdpSocket::bind("127.0.0.1:0").unwrap();
    let itself = Pid::this();
    let clock = on.parse().ok().map(|id| {
        let id = Pid::from_raw(id);
        nix::time::clock_getcpuclockid(id).unwrap()
    });
    match lock {
        Lock::Engine => flab_extension::lock().unwrap(),
        Lock::Compiling => drop(flab_extension::lock_compiling().unwrap()),
        Lock::Closed => drop(flab_extension::lock_compiling().unwrap().close().unwrap()),
    }
    let tried = match what {
        "open" => File::open(on).map(drop),
        "create" => File::create(on).map(drop),
        "list" => fs::read_dir(on).map(drop),
        "look" => fs::metadata(on).map(drop),
        "remove" => fs::remove_file(on),
        "read what was open" => open.read(&mut [0; 10]).map(drop),
        "write what was open" => open.write(b"x").map(drop),
        "connect" => TcpStream::connect(on).map(drop),
        "listen" => UdpSocket::bind(on).map(drop),
        "connect to a socket" => UnixStream::connect(on).map(drop),
        "start" => Command::new(on).status().map(drop),
        "thread" => std::thread::Builder::new().spawn(|| {}).map(drop),
        "connect what was open" => bound.connect(on),
        "send a signal" => kill(itself, None).map_err(Into::into),
        "be traced" => nix::sys::ptrace::traceme().map_err(Into::into),
        "read memory of a process" => {
            let from = RemoteIoVec {
                base: memory.as_ptr() as usize,
                len: 1,
            };
            let mut into = [0];
            let mut into = [IoSliceMut::new(&mut into)];
            let read = process_vm_readv(itself, &mut into, &[from]);
            read.map(drop).map_err(Into::into)
        }
        "the time of a process" => {
            let time = nix::time::clock_gettime(clock.unwrap());
            time.map(drop).map_err(Into::into)
        }
        "code in memory" => memory.make_exec().map(drop),
        "calculate" => {
            let sum: u64 = vec![1_u64; 1_000_000].iter().sum();
            assert_eq!(sum, 1_000_000);
            Ok(())
        }
        _ => panic!("there is no {what}"),
    };
    match tried {
        Ok(()) => println!("did"),
        Err(error) => println!("didn't: {error}"),
    }
}
