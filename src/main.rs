//! KL0XColor: sits in the tray, keeps the screen colours, answers the kl0x command.
#![windows_subsystem = "windows"]

mod app;
mod canvas;
mod client;
mod engine;
mod look;
mod nvapi;
mod ui;
mod update;

use app::App;
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::time::Duration;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::Storage::FileSystem::{FlushFileBuffers, ReadFile, WriteFile, PIPE_ACCESS_DUPLEX};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Pipes::*;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcess, SetProcessWorkingSetSize};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_F9};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;
const WM_COMMAND_LINE: u32 = WM_APP + 2;
const WM_FINISH: u32 = WM_APP + 3;
pub const WM_UPDATE_CHECKED: u32 = WM_APP + 4;
pub const WM_UPDATE_FAILED: u32 = WM_APP + 5;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static TRAY_READY: Cell<bool> = const { Cell::new(false) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    static TICK: Cell<u32> = const { Cell::new(0) };
}

/// Runs `f` on the app state. None while the state is already in use further up the stack.
pub fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Redraws the settings window, if it is open.
pub fn refresh() {
    if let Some(w) = with(|a| a.window).filter(|w| !w.is_null()) {
        unsafe { InvalidateRect(w, null(), 0) };
    }
}

fn main() {
    unsafe {
        CreateMutexW(null(), 1, wide(r"Local\KL0XColor").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            AllowSetForegroundWindow(ASFW_ANY);
            client::send("show", Duration::from_secs(3));
            return;
        }

        let module = GetModuleHandleW(null());
        let class = wide("KL0XColorHost");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(host_proc);
        wc.hInstance = module;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        TASKBAR_CREATED.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        // Hidden but top-level: message-only windows do not hear about sign-out or a restarted taskbar.
        let host = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), module, null());

        let state = App::new();
        APP.with(|a| *a.borrow_mut() = Some(state));
        with(App::sync);
        add_tray(host);
        RegisterHotKey(host, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_F9 as u32);
        SetTimer(host, 1, 500, None);
        let target = host as usize;
        std::thread::Builder::new().stack_size(128 * 1024).spawn(move || serve_pipe(target as HWND)).ok();

        if std::env::args().any(|a| a == "--tray") {
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        } else {
            ui::open();
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        with(App::shutdown);
        Shell_NotifyIconW(NIM_DELETE, &tray_data(host));
    }
}

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            let tick = TICK.get().wrapping_add(1);
            TICK.set(tick);
            let changed = with(|a| {
                if tick % 3 == 0 {
                    a.repair_if_overwritten();
                }
                a.save();
                a.sync()
            });
            if changed == Some(true) {
                refresh();
            }
            if !TRAY_READY.get() {
                add_tray(hwnd);
            }
            0
        }
        WM_HOTKEY => {
            toggle();
            0
        }
        WM_TRAY => {
            match (lp & 0xFFFF) as u32 {
                WM_LBUTTONUP => ui::open(),
                WM_RBUTTONUP => tray_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_COMMAND_LINE => {
            let (line, reply) = (&*(wp as *const String), &mut *(lp as *mut String));
            *reply = match line.trim().to_lowercase().as_str() {
                "show" => {
                    ui::open();
                    "KL0XColor otwarty.".into()
                }
                "quit" => {
                    with(App::shutdown);
                    "Zamknięto, kolory przywrócone.".into()
                }
                _ => with(|a| {
                    let r = a.execute(line);
                    a.sync();
                    a.save();
                    r
                })
                .unwrap_or_else(|| "!Program jest zajęty, spróbuj jeszcze raz.".into()),
            };
            refresh();
            0
        }
        WM_FINISH => {
            PostQuitMessage(0);
            0
        }
        WM_QUERYENDSESSION => 1,
        WM_ENDSESSION => {
            if wp != 0 {
                with(App::shutdown);
            }
            0
        }
        _ if msg != 0 && msg == TASKBAR_CREATED.get() => {
            add_tray(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn toggle() {
    with(|a| {
        a.set_on(!a.on);
        a.sync();
    });
    refresh();
}

unsafe fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut d: NOTIFYICONDATAW = std::mem::zeroed();
    d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    d.hWnd = hwnd;
    d.uID = 1;
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = LoadIconW(GetModuleHandleW(null()), 1 as *const u16);
    for (to, from) in d.szTip.iter_mut().zip(wide("KL0XColor")) {
        *to = from;
    }
    d
}

unsafe fn add_tray(hwnd: HWND) {
    TRAY_READY.set(Shell_NotifyIconW(NIM_ADD, &tray_data(hwnd)) != 0);
}

unsafe fn tray_menu(hwnd: HWND) {
    let on = with(|a| a.on).unwrap_or(false);
    let menu = CreatePopupMenu();
    AppendMenuW(menu, MF_STRING, 1, wide("Otwórz").as_ptr());
    AppendMenuW(menu, MF_STRING | if on { MF_CHECKED } else { 0 }, 2, wide("Kolory włączone").as_ptr());
    AppendMenuW(menu, MF_STRING, 3, wide("Zamknij").as_ptr());
    let mut at = POINT { x: 0, y: 0 };
    GetCursorPos(&mut at);
    // Without this the menu would stay open after a click elsewhere.
    SetForegroundWindow(hwnd);
    let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, hwnd, null());
    DestroyMenu(menu);
    match chosen {
        1 => ui::open(),
        2 => toggle(),
        3 => PostQuitMessage(0),
        _ => {}
    }
}

/// Answers kl0x.exe. One client at a time; the work itself happens on the main thread.
fn serve_pipe(host: HWND) {
    let name = wide(&client::pipe_name());
    loop {
        unsafe {
            let pipe = CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 4096, 4096, 0, null());
            if pipe == INVALID_HANDLE_VALUE {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            if ConnectNamedPipe(pipe, null_mut()) == 0 && GetLastError() != ERROR_PIPE_CONNECTED {
                CloseHandle(pipe);
                continue;
            }
            let mut line = Vec::new();
            let mut buf = [0u8; 512];
            let mut n = 0u32;
            while !line.contains(&b'\n') && line.len() < 4096 && ReadFile(pipe, buf.as_mut_ptr(), 512, &mut n, null_mut()) != 0 && n > 0 {
                line.extend_from_slice(&buf[..n as usize]);
            }
            let line = String::from_utf8_lossy(&line).trim().to_string();
            let mut reply = String::new();
            if !line.is_empty() {
                SendMessageW(host, WM_COMMAND_LINE, &line as *const String as WPARAM, &mut reply as *mut String as LPARAM);
                reply.push('\n');
                WriteFile(pipe, reply.as_ptr(), reply.len() as u32, &mut n, null_mut());
                FlushFileBuffers(pipe);
            }
            CloseHandle(pipe);
            if line.eq_ignore_ascii_case("quit") {
                PostMessageW(host, WM_FINISH, 0, 0);
                return;
            }
        }
    }
}
