//! Settings, and the decision when the colours are on.
use crate::engine::Engine;
use crate::look::{fold, Look, COUNT, PARAMS, PRESETS};
use std::path::PathBuf;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

pub struct App {
    pub look: Look,
    pub mine: Option<Look>,
    pub on: bool,
    pub games_only: bool,
    pub autostart: bool,
    pub games: Vec<String>,
    pub engine: Engine,
    /// The settings window while it is open; sliders preview there even in games-only mode.
    pub window: HWND,
    pub closing: bool,
    settings_file: PathBuf,
    /// A test run with its own data folder must not register itself in Windows.
    portable: bool,
    dirty: bool,
    unsaved: bool,
}

impl App {
    pub fn new() -> App {
        let custom = std::env::var_os("KL0XCOLOR_HOME").filter(|v| !v.is_empty());
        let portable = custom.is_some();
        let dir = custom.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("KL0XColor"));
        let _ = std::fs::create_dir_all(&dir);
        let mut a = App {
            look: PRESETS[1].1,
            mine: None,
            on: true,
            games_only: false,
            autostart: true,
            games: Vec::new(),
            engine: Engine::new(dir.join("restore.txt")),
            window: null_mut(),
            closing: false,
            settings_file: dir.join("settings.ini"),
            portable,
            dirty: true,
            unsaved: true,
        };
        let text = std::fs::read_to_string(&a.settings_file).unwrap_or_default();
        for (key, v) in text.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')) {
            match key {
                "look" => a.look = Look::parse(v),
                "mine" => a.mine = Some(Look::parse(v)),
                "on" => a.on = v == "1",
                "gamesOnly" => a.games_only = v == "1",
                "autostart" => a.autostart = v == "1",
                "game" => a.games.push(v.to_string()),
                _ => {}
            }
        }
        a.register_autostart();
        a.save();
        a
    }

    pub fn save(&mut self) {
        if !std::mem::take(&mut self.unsaved) {
            return;
        }
        let b = |v: bool| v as u8;
        let mut out = format!("look={}\non={}\ngamesOnly={}\nautostart={}\n", self.look.serialize(), b(self.on), b(self.games_only), b(self.autostart));
        if let Some(m) = &self.mine {
            out += &format!("mine={}\n", m.serialize());
        }
        for g in &self.games {
            out += &format!("game={g}\n");
        }
        let _ = std::fs::write(&self.settings_file, out);
    }

    pub fn touch(&mut self) {
        self.dirty = true;
        self.unsaved = true;
    }

    pub fn set_look(&mut self, look: Look) {
        self.look = look;
        self.on = true;
        self.touch();
    }

    pub fn set_on(&mut self, on: bool) {
        self.on = on;
        self.touch();
    }

    pub fn set_autostart(&mut self, on: bool) {
        self.autostart = on;
        self.unsaved = true;
        self.register_autostart();
    }

    fn register_autostart(&self) {
        if self.portable {
            return;
        }
        let key = crate::wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
        let name = crate::wide("KL0XColor");
        unsafe {
            if self.autostart {
                let exe = std::env::current_exe().unwrap_or_default();
                let cmd = crate::wide(&format!("\"{}\" --tray", exe.display()));
                RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, cmd.as_ptr().cast(), (cmd.len() * 2) as u32);
            } else {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
            }
        }
    }

    fn wanted(&self) -> bool {
        if !self.on || !self.games_only {
            return self.on;
        }
        let front = unsafe { GetForegroundWindow() };
        (!front.is_null() && front == self.window) || window_exe(front).is_some_and(|e| self.games.contains(&e))
    }

    /// Brings the screen in line with the settings. True when something changed.
    pub fn sync(&mut self) -> bool {
        if self.closing {
            return false;
        }
        let wanted = self.wanted();
        let dirty = std::mem::take(&mut self.dirty);
        if wanted == self.engine.active && !(wanted && dirty) {
            return false;
        }
        if wanted {
            self.engine.apply(&self.look);
        } else {
            self.engine.restore();
        }
        true
    }

    /// Games reset the gamma ramp when they start or change resolution.
    pub fn repair_if_overwritten(&mut self) {
        if self.engine.was_overwritten() {
            self.dirty = true;
        }
    }

    pub fn factory_reset(&mut self) {
        self.set_on(false);
        self.engine.factory_reset();
    }

    pub fn shutdown(&mut self) {
        self.closing = true;
        self.save();
        if self.engine.active {
            self.engine.restore();
        }
    }

    pub fn add_game(&mut self, exe: String) {
        if !self.games.contains(&exe) {
            self.games.push(exe);
        }
        self.games_only = true;
        self.touch();
    }

    pub fn remove_game(&mut self, exe: &str) -> bool {
        let before = self.games.len();
        self.games.retain(|g| g != exe);
        self.touch();
        self.games.len() != before
    }

    /// Runs one CLI command. Replies starting with "!" are errors.
    pub fn execute(&mut self, line: &str) -> String {
        let a: Vec<&str> = line.split_whitespace().collect();
        let sub = a.get(1).map(|s| s.to_lowercase()).unwrap_or_default();
        let on_off = |on| if on { "Kolory włączone." } else { "Kolory wyłączone." }.to_string();
        match a.first().map(|s| s.to_lowercase()).as_deref().unwrap_or("") {
            "on" => {
                self.set_on(true);
                self.sync();
                self.status()
            }
            "off" => {
                self.set_on(false);
                on_off(false)
            }
            "toggle" => {
                self.set_on(!self.on);
                on_off(self.on)
            }
            "status" => {
                self.sync();
                format!("{}\n\n{}", self.status(), self.engine.diagnose())
            }
            "presets" => {
                let mut names: Vec<&str> = PRESETS.iter().map(|p| p.0).collect();
                if self.mine.is_some() {
                    names.push("Moje");
                }
                names.join("\n")
            }
            "preset" => {
                let name = a[1..].join(" ");
                let built_in = PRESETS.iter().find(|p| fold(p.0) == fold(&name)).copied();
                match built_in.or(self.mine.filter(|_| fold(&name) == "moje").map(|m| ("Moje", m))) {
                    Some((name, look)) => {
                        self.set_look(look);
                        format!("Preset: {name}")
                    }
                    None => format!("!Nie ma presetu \"{name}\". Lista: kl0x presets"),
                }
            }
            "set" => {
                let index = PARAMS.iter().position(|p| p.key == fold(&sub));
                match (index, a.get(2).and_then(|v| v.parse().ok()), a.len()) {
                    (Some(i), Some(v), 3) => {
                        let mut look = self.look;
                        look.set(i, v);
                        self.set_look(look);
                        self.sync();
                        let note = self.engine.warning.as_ref().map(|w| format!("\n{w}")).unwrap_or_default();
                        format!("{}: {}{note}", PARAMS[i].label, look.0[i])
                    }
                    _ => "!Użycie: kl0x set zywosc 80".into(),
                }
            }
            "mode" => {
                self.games_only = match sub.as_str() {
                    "games" => true,
                    "always" => false,
                    _ => return "!Użycie: kl0x mode always albo kl0x mode games".into(),
                };
                self.touch();
                if self.games_only { "Kolory tylko w grach z listy." } else { "Kolory zawsze włączone." }.into()
            }
            "game" => {
                let exe = normalize_exe(&a.get(2..).unwrap_or_default().join(" "));
                match sub.as_str() {
                    "add" if !exe.is_empty() => {
                        self.add_game(exe.clone());
                        format!("Dodano: {exe}")
                    }
                    "remove" if !exe.is_empty() => {
                        if self.remove_game(&exe) { format!("Usunięto: {exe}") } else { format!("!Nie ma na liście: {exe}") }
                    }
                    _ => "!Użycie: kl0x game add cs2.exe".into(),
                }
            }
            "autostart" => match sub.as_str() {
                "on" => {
                    self.set_autostart(true);
                    "Uruchomi się razem z Windowsem.".into()
                }
                "off" => {
                    self.set_autostart(false);
                    "Autostart wyłączony.".into()
                }
                _ => "!Użycie: kl0x autostart on albo off".into(),
            },
            "reset" => {
                self.factory_reset();
                "Przywrócono fabryczne kolory.".into()
            }
            other => format!("!Nie znam komendy \"{other}\". Wpisz: kl0x help"),
        }
    }

    pub fn state_name(&self) -> &'static str {
        match (self.on, self.engine.active) {
            (false, _) => "wyłączone",
            (_, true) => "włączone",
            _ => "czekają na grę",
        }
    }

    fn status(&self) -> String {
        let mut s = format!("Kolory: {}", self.state_name());
        for i in 0..COUNT {
            s += &format!("\n  {:<12}{}", PARAMS[i].label, self.look.0[i]);
        }
        if self.games_only {
            s += &format!("\nTylko w grach: {}", if self.games.is_empty() { "(pusta lista)".into() } else { self.games.join(", ") });
        }
        s += &format!("\nStart z Windowsem: {}", if self.autostart { "tak" } else { "nie" });
        if let Some(w) = &self.engine.warning {
            s += &format!("\nUwaga: {w}");
        }
        s
    }
}

pub fn normalize_exe(s: &str) -> String {
    let s = s.trim().trim_matches('"').rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    if s.is_empty() || s.ends_with(".exe") { s } else { s + ".exe" }
}

/// Lower-case exe name of the program that owns a window.
pub fn window_exe(hwnd: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(process);
        (ok != 0).then(|| normalize_exe(&String::from_utf16_lossy(&buf[..len as usize])))
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_exe;

    #[test]
    fn exe_names() {
        assert_eq!(normalize_exe(r#""C:\Gry\CS2.EXE""#), "cs2.exe");
        assert_eq!(normalize_exe("Rob Run"), "rob run.exe");
        assert_eq!(normalize_exe("  "), "");
    }
}
