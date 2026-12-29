//! Finds the latest GitHub release and runs the installer. Both block, so call them from a worker thread.
use std::os::windows::process::CommandExt;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;

pub type Version = (u32, u32, u32);

pub fn parse(s: &str) -> Option<Version> {
    let mut n = s.trim().trim_start_matches('v').split('.').map(|p| p.parse().ok());
    Some((n.next()??, n.next()??, n.next()??))
}

pub fn current() -> Version {
    parse(env!("CARGO_PKG_VERSION")).unwrap_or_default()
}

pub fn show(v: Version) -> String {
    format!("{}.{}.{}", v.0, v.1, v.2)
}

/// /releases/latest redirects to /releases/tag/vX.Y.Z, so the address alone tells the version.
pub fn latest() -> Result<Version, &'static str> {
    let location = unsafe { redirect_target() }.ok_or("brak połączenia z GitHubem")?;
    parse(location.rsplit('/').next().unwrap_or("")).ok_or("brak wydania na GitHubie")
}

struct Handle(*mut core::ffi::c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

unsafe fn redirect_target() -> Option<String> {
    let handle = |h: *mut core::ffi::c_void| (!h.is_null()).then_some(Handle(h));
    let w = crate::wide;
    let session = handle(WinHttpOpen(w("KL0XColor").as_ptr(), 4 /* automatic proxy */, null(), null(), 0))?;
    WinHttpSetTimeouts(session.0, 10000, 10000, 10000, 10000);
    let host = handle(WinHttpConnect(session.0, w("github.com").as_ptr(), 443, 0))?;
    let request = handle(WinHttpOpenRequest(
        host.0, w("HEAD").as_ptr(), w("/kl0xzewiakk/KL0XColor/releases/latest").as_ptr(),
        null(), null(), null(), 0x0080_0000, /* https */
    ))?;
    let no_redirects = 2u32;
    WinHttpSetOption(request.0, 63 /* disable feature */, (&no_redirects as *const u32).cast(), 4);
    if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut bytes = (buf.len() * 2) as u32;
    if WinHttpQueryHeaders(request.0, 33 /* Location */, null(), buf.as_mut_ptr().cast(), &mut bytes, null_mut()) == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..bytes as usize / 2]))
}

/// The installer closes this app and opens the new one, so this returns only on failure.
pub fn install() -> &'static str {
    const NO_WINDOW: u32 = 0x0800_0000;
    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command"])
        .arg("irm https://raw.githubusercontent.com/kl0xzewiakk/KL0XColor/main/install.ps1 | iex")
        .creation_flags(NO_WINDOW)
        .status();
    match status {
        Ok(s) if s.success() => "program nie uruchomił się ponownie",
        _ => "sprawdź internet i spróbuj jeszcze raz",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert_eq!(parse("v1.1.10"), Some((1, 1, 10)));
        assert!(parse("1.1.10") > parse("1.1.9"));
        assert_eq!(parse("latest"), None);
    }
}
