//! kl0x.exe: passes one command to the running KL0XColor app, starting it when needed.
#[path = "../client.rs"]
mod client;

use std::process::{exit, Command};
use std::time::Duration;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};

const HELP: &str = "KL0XColor - podkręca kolory całego ekranu

  kl0x                     otwiera okno
  kl0x on | off | toggle   włącza / wyłącza kolory
  kl0x preset <nazwa>      ustawia preset, np. kl0x preset neon
  kl0x presets             lista presetów
  kl0x set <co> <ile>      zywosc 0-100, nasycenie 0-300, gamma 50-250,
                           jasnosc -50-50, kontrast 50-200, temperatura -50-50
  kl0x status              co jest teraz ustawione
  kl0x mode always|games   kolory zawsze albo tylko w grach z listy
  kl0x game add <exe>      dodaje grę, np. kl0x game add cs2.exe
  kl0x game remove <exe>   usuwa grę
  kl0x autostart on|off    start razem z Windowsem
  kl0x update check        sprawdza, czy jest nowa wersja
  kl0x update              aktualizuje do najnowszej wersji
  kl0x reset               naprawia kolory (ustawienia fabryczne)
  kl0x quit                zamyka program i przywraca kolory

  Skrót w grze: Ctrl+Alt+F9";
const UPDATE: &str = "irm https://raw.githubusercontent.com/kl0xzewiakk/KL0XColor/main/update.ps1 | iex";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = if args.is_empty() { "show".to_string() } else { args.join(" ") };
    match args.first().map(|a| a.to_lowercase()).as_deref() {
        Some("help" | "--help" | "-h" | "/?") => return println!("{HELP}"),
        Some("update") => {
            let check = args.get(1).is_some_and(|a| a.eq_ignore_ascii_case("check"));
            let status = Command::new("powershell.exe")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", UPDATE])
                .env("KL0XCOLOR_CHECK_ONLY", if check { "1" } else { "" })
                .status();
            exit(status.ok().and_then(|s| s.code()).unwrap_or(1));
        }
        _ => {}
    }

    // Lets the app bring its window to the front.
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    let mut reply = client::send(&cmd, Duration::from_millis(200));
    if reply.is_none() {
        if cmd.eq_ignore_ascii_case("quit") {
            return println!("KL0XColor nie jest uruchomiony.");
        }
        let app = std::env::current_exe().unwrap_or_default().with_file_name("KL0XColor.exe");
        if !app.exists() {
            eprintln!("Nie ma pliku KL0XColor.exe obok kl0x.exe.");
            exit(1);
        }
        // Shell execute keeps the app from holding this console's output handles.
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (file, arg) = (wide(&app.to_string_lossy()), wide("--tray"));
        unsafe { ShellExecuteW(std::ptr::null_mut(), std::ptr::null(), file.as_ptr(), arg.as_ptr(), std::ptr::null(), 1) };
        reply = client::send(&cmd, Duration::from_secs(15));
    }
    match reply {
        Some(r) if r.starts_with('!') => {
            eprintln!("{}", &r[1..]);
            exit(1);
        }
        Some(r) => println!("{r}"),
        None => {
            eprintln!("KL0XColor nie odpowiada.");
            exit(1);
        }
    }
}
