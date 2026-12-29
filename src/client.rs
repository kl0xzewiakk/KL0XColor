//! Talks to the running app over its named pipe.
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::time::{Duration, Instant};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;

pub fn pipe_name() -> String {
    let mut session = 0u32;
    unsafe { ProcessIdToSessionId(std::process::id(), &mut session) };
    format!(r"\\.\pipe\KL0XColor-{session}")
}

/// Sends one command. None when the app does not answer in time.
pub fn send(cmd: &str, timeout: Duration) -> Option<String> {
    let name = pipe_name();
    let start = Instant::now();
    loop {
        if let Ok(mut pipe) = OpenOptions::new().read(true).write(true).open(&name) {
            let mut reply = Vec::new();
            if pipe.write_all(format!("{cmd}\n").as_bytes()).is_ok() && pipe.read_to_end(&mut reply).is_ok() && !reply.is_empty() {
                return Some(String::from_utf8_lossy(&reply).trim_end().to_string());
            }
        }
        if start.elapsed() >= timeout {
            return None;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}
