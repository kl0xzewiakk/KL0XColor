//! The settings window. It exists only while open; closing it frees everything and leaves the tray icon.
use crate::app::{normalize_exe, window_exe, App};
use crate::canvas::{Canvas, GdiPlus, Rect};
use crate::look::{Look, COUNT, PARAMS, PRESETS};
use crate::update::{self, Version};
use crate::{refresh, wide, with, WM_UPDATE_CHECKED, WM_UPDATE_FAILED};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 924.0;
const H: f32 = 648.0;
const BG: u32 = 0x161718;
const PANEL: u32 = 0x212325;
const BUTTON: u32 = 0x2A2C2F;
const HOVER: u32 = 0x3A3C3F;
const FG: u32 = 0xF1F1EF;
const MUTED: u32 = 0x9B9C9E;
const GREEN: u32 = 0x23A55A;

/// Each track shows what its slider does.
const TRACKS: [&[u32]; COUNT] = [
    &[0x6B6B6B, 0xA8776F, 0xC9A03A, 0x4FB35B, 0x2F9BE0, 0xD43BC0],
    &[0x808080, 0xE0483C, 0xF2C21A, 0x22C55E, 0x1E90FF, 0xE61EC8],
    &[0x0E0E0E, 0x5A5A5A, 0xD8D8D8],
    &[0x000000, 0x808080, 0xFFFFFF],
    &[0x7A7A7A, 0x7A7A7A, 0x000000, 0xFFFFFF],
    &[0x3E8BFF, 0xE8E8E8, 0xFF9A2E],
];

#[derive(Clone, PartialEq)]
enum Item {
    Slider(usize),
    SaveMine,
    Repair,
    Power,
    Preset(usize),
    Autostart,
    GamesOnly,
    AddGame,
    Game(String),
    CheckUpdate,
    InstallUpdate,
}

struct Ui {
    _gdi: GdiPlus,
    items: Vec<(Item, Rect)>,
    hover: Option<Item>,
    pressed: Option<Item>,
    focus: Option<Item>,
    last_apply: Option<Instant>,
    update_text: String,
    can_check: bool,
    can_install: bool,
}

thread_local!(static UI: RefCell<Option<Ui>> = const { RefCell::new(None) });

fn ui<T>(f: impl FnOnce(&mut Ui) -> T) -> Option<T> {
    UI.with(|u| u.try_borrow_mut().ok().and_then(|mut u| u.as_mut().map(f)))
}

fn version_text() -> String {
    format!("Wersja {}", update::show(update::current()))
}

pub fn open() {
    let existing = with(|a| a.window).unwrap_or(null_mut());
    if !existing.is_null() {
        unsafe {
            ShowWindow(existing, SW_RESTORE);
            SetForegroundWindow(existing);
        }
        return;
    }
    let state = Ui {
        _gdi: GdiPlus::start(),
        items: Vec::new(),
        hover: None,
        pressed: None,
        focus: None,
        last_apply: None,
        update_text: version_text(),
        can_check: true,
        can_install: false,
    };
    UI.with(|u| *u.borrow_mut() = Some(state));
    unsafe {
        let module = GetModuleHandleW(null());
        let class = wide("KL0XColorWindow");
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: module,
            hIcon: LoadIconW(module, 1 as *const u16),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let dpi = GetDpiForSystem();
        let (w, h) = outer_size(style, dpi);
        let mut area: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        let x = area.left + ((area.right - area.left - w) / 2).max(0);
        let y = area.top + ((area.bottom - area.top - h) / 2).max(0);
        let hwnd = CreateWindowExW(0, class.as_ptr(), wide("KL0XColor").as_ptr(), style, x, y, w, h, null_mut(), null_mut(), module, null());
        let dark = 1i32;
        DwmSetWindowAttribute(hwnd, 20, (&dark as *const i32).cast(), 4);
        with(|a| a.window = hwnd);
        ShowWindow(hwnd, SW_SHOWNORMAL);
        SetForegroundWindow(hwnd);
    }
}

unsafe fn outer_size(style: u32, dpi: u32) -> (i32, i32) {
    let s = dpi as f32 / 96.0;
    let mut r = RECT { left: 0, top: 0, right: (W * s) as i32, bottom: (H * s) as i32 };
    AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi);
    (r.right - r.left, r.bottom - r.top)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let mouse = || ((lp & 0xFFFF) as i16 as f32 / scale, (lp >> 16 & 0xFFFF) as i16 as f32 / scale);
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            paint(hwnd, scale);
            return 0;
        }
        WM_DPICHANGED => {
            let r = &*(lp as *const RECT);
            SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            InvalidateRect(hwnd, null(), 0);
            return 0;
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let (x, y) = mouse();
            let hit = hit(x, y);
            ui(|u| {
                u.pressed = hit.clone();
                u.focus = None;
            });
            if let Some(Item::Slider(i)) = hit {
                SetCapture(hwnd);
                if msg == WM_LBUTTONDBLCLK {
                    ui(|u| u.pressed = None);
                    set_value(i, PARAMS[i].default, true);
                } else {
                    drag(i, x);
                }
            }
            refresh();
            return 0;
        }
        WM_MOUSEMOVE => {
            let (x, y) = mouse();
            if let Some(Item::Slider(i)) = ui(|u| u.pressed.clone()).flatten() {
                drag(i, x);
                return 0;
            }
            let hit = hit(x, y);
            SetCursor(LoadCursorW(null_mut(), if hit.is_some() { IDC_HAND } else { IDC_ARROW }));
            if ui(|u| std::mem::replace(&mut u.hover, hit.clone()) != hit) == Some(true) {
                InvalidateRect(hwnd, null(), 0);
            }
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            return 0;
        }
        WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => return 1,
        WM_MOUSELEAVE => {
            ui(|u| u.hover = None);
            InvalidateRect(hwnd, null(), 0);
            return 0;
        }
        WM_LBUTTONUP => {
            let (x, y) = mouse();
            ReleaseCapture();
            let pressed = ui(|u| u.pressed.take()).flatten();
            match pressed {
                Some(Item::Slider(_)) => {
                    with(App::sync);
                }
                Some(item) if hit(x, y).as_ref() == Some(&item) => activate(hwnd, item),
                _ => {}
            }
            refresh();
            return 0;
        }
        WM_CAPTURECHANGED => {
            ui(|u| u.pressed = None);
            return 0;
        }
        WM_KEYDOWN => {
            key(hwnd, wp as u16);
            return 0;
        }
        WM_ACTIVATE => {
            // Games-only mode previews the colours while this window is in front.
            with(App::sync);
            refresh();
        }
        WM_UPDATE_CHECKED => {
            let result = *Box::from_raw(lp as *mut Result<Version, &'static str>);
            ui(|u| {
                u.can_check = true;
                u.can_install = matches!(result, Ok(v) if v > update::current());
                u.update_text = match result {
                    Err(e) => format!("Nie udało się sprawdzić: {e}"),
                    Ok(v) if u.can_install => format!("Jest nowa wersja {} (masz {})", update::show(v), update::show(update::current())),
                    Ok(_) => format!("{}, najnowsza", version_text()),
                };
            });
            refresh();
            return 0;
        }
        WM_UPDATE_FAILED => {
            let error = *Box::from_raw(lp as *mut &'static str);
            ui(|u| {
                u.can_check = true;
                u.can_install = true;
                u.update_text = format!("Aktualizacja się nie udała: {error}");
            });
            refresh();
            return 0;
        }
        WM_DESTROY => {
            with(|a| {
                a.window = null_mut();
                a.save();
            });
            UI.with(|u| u.borrow_mut().take());
            // Hand the memory used by drawing back to Windows.
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

// ---- input ----------------------------------------------------------------------------

fn enabled(u: &Ui, a: &App, item: &Item) -> bool {
    match item {
        Item::CheckUpdate => u.can_check,
        Item::InstallUpdate => u.can_install,
        Item::Preset(i) => *i < PRESETS.len() || a.mine.is_some(),
        _ => true,
    }
}

fn hit(x: f32, y: f32) -> Option<Item> {
    with(|a| ui(|u| u.items.iter().find(|(i, r)| r.contains(x, y) && enabled(u, a, i)).map(|(i, _)| i.clone())).flatten()).flatten()
}

fn drag(i: usize, x: f32) {
    let r = slider_rect(i);
    let t = ((x - r.x - 7.0) / (r.w - 14.0)).clamp(0.0, 1.0);
    let p = &PARAMS[i];
    set_value(i, p.min + (t * (p.max - p.min) as f32).round() as i32, false);
}

/// While dragging, the screen is updated at most about 60 times a second; the timer catches the last step.
fn set_value(i: usize, value: i32, now: bool) {
    let due = ui(|u| {
        let due = now || u.last_apply.is_none_or(|t| t.elapsed().as_millis() >= 15);
        if due {
            u.last_apply = Some(Instant::now());
        }
        due
    });
    with(|a| {
        let mut look = a.look;
        look.set(i, value);
        if look != a.look || !a.on {
            a.set_look(look);
        }
        if due == Some(true) {
            a.sync();
        }
    });
    refresh();
}

fn key(hwnd: HWND, vk: u16) {
    let focus = ui(|u| u.focus.clone()).flatten();
    match (vk, focus) {
        (VK_ESCAPE, _) => unsafe {
            DestroyWindow(hwnd);
        },
        (VK_TAB, focus) => {
            let back = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
            with(|a| {
                ui(|u| {
                    let list: Vec<Item> = u.items.iter().map(|(i, _)| i.clone()).filter(|i| enabled(u, a, i)).collect();
                    let n = list.len();
                    let at = focus.and_then(|f| list.iter().position(|i| *i == f));
                    let next = match (at, back) {
                        (None, false) => 0,
                        (None, true) => n - 1,
                        (Some(k), false) => (k + 1) % n,
                        (Some(k), true) => (k + n - 1) % n,
                    };
                    u.focus = list.get(next).cloned();
                })
            });
            refresh();
        }
        (VK_LEFT | VK_DOWN | VK_RIGHT | VK_UP, Some(Item::Slider(i))) => {
            let step = if vk == VK_LEFT || vk == VK_DOWN { -1 } else { 1 };
            let value = with(|a| a.look.0[i]).unwrap_or(PARAMS[i].default);
            set_value(i, value + step, true);
        }
        (VK_SPACE | VK_RETURN, Some(item)) => {
            activate(hwnd, item);
            refresh();
        }
        _ => {}
    }
}

fn activate(hwnd: HWND, item: Item) {
    match item {
        Item::Slider(_) => {}
        Item::Power => {
            with(|a| a.set_on(!a.on));
        }
        Item::Preset(i) => {
            with(|a| {
                if let Some(look) = PRESETS.get(i).map(|p| p.1).or(a.mine) {
                    a.set_look(look);
                }
            });
        }
        Item::SaveMine => {
            with(|a| {
                a.mine = Some(a.look);
                a.touch();
            });
        }
        Item::Repair => {
            with(App::factory_reset);
        }
        Item::Autostart => {
            with(|a| a.set_autostart(!a.autostart));
        }
        Item::GamesOnly => {
            with(|a| {
                a.games_only = !a.games_only;
                a.touch();
            });
        }
        Item::Game(exe) => {
            with(|a| a.remove_game(&exe));
        }
        Item::AddGame => game_menu(hwnd),
        Item::CheckUpdate => {
            ui(|u| {
                u.can_check = false;
                u.can_install = false;
                u.update_text = "Sprawdzam...".into();
            });
            let target = hwnd as usize;
            std::thread::spawn(move || post(target, WM_UPDATE_CHECKED, update::latest()));
        }
        Item::InstallUpdate => {
            ui(|u| {
                u.can_check = false;
                u.can_install = false;
                u.update_text = "Aktualizuję, program zaraz otworzy się ponownie...".into();
            });
            let target = hwnd as usize;
            std::thread::spawn(move || post(target, WM_UPDATE_FAILED, update::install()));
        }
    }
    with(App::sync);
}

fn post<T>(hwnd: usize, msg: u32, value: T) {
    let p = Box::into_raw(Box::new(value));
    unsafe {
        if PostMessageW(hwnd as HWND, msg, 0, p as LPARAM) == 0 {
            // The window was closed in the meantime.
            drop(Box::from_raw(p));
        }
    }
}

unsafe extern "system" fn collect_window(hwnd: HWND, lp: LPARAM) -> BOOL {
    let list = &mut *(lp as *mut Vec<(String, String)>);
    let mut title = [0u16; 128];
    if IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() {
        let n = GetWindowTextW(hwnd, title.as_mut_ptr(), 128);
        if n > 0 {
            if let Some(exe) = window_exe(hwnd) {
                if exe != "kl0xcolor.exe" && !list.iter().any(|(e, _)| *e == exe) {
                    list.push((exe, String::from_utf16_lossy(&title[..n as usize])));
                }
            }
        }
    }
    1
}

/// Games on the list are ticked; choosing one again removes it.
fn game_menu(hwnd: HWND) {
    let games = with(|a| a.games.clone()).unwrap_or_default();
    let mut entries: Vec<(String, String)> = games.iter().map(|g| (g.clone(), g.clone())).collect();
    unsafe {
        let mut open: Vec<(String, String)> = Vec::new();
        EnumWindows(Some(collect_window), &mut open as *mut _ as LPARAM);
        entries.extend(open.into_iter().filter(|(e, _)| !games.contains(e)).map(|(e, t)| (format!("{t}  ({e})").replace('&', "&&"), e)).map(|(t, e)| (e, t)));

        let menu = CreatePopupMenu();
        for (n, (_, text)) in entries.iter().enumerate() {
            let flags = MF_STRING | if n < games.len() { MF_CHECKED } else { 0 };
            AppendMenuW(menu, flags, n + 1, wide(text).as_ptr());
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, 9999, wide("Wybierz plik .exe").as_ptr());
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_LEFTALIGN, at.x, at.y, 0, hwnd, null()) as usize;
        DestroyMenu(menu);
        if chosen == 9999 {
            if let Some(exe) = pick_exe(hwnd) {
                with(|a| a.add_game(exe));
            }
        } else if chosen > 0 && chosen <= games.len() {
            with(|a| a.remove_game(&games[chosen - 1]));
        } else if chosen > 0 {
            with(|a| a.add_game(entries[chosen - 1].0.clone()));
        }
    }
}

unsafe fn pick_exe(hwnd: HWND) -> Option<String> {
    let mut file = [0u16; 1024];
    let filter = wide("Programy (*.exe)\0*.exe\0");
    let mut o: OPENFILENAMEW = std::mem::zeroed();
    o.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = hwnd;
    o.lpstrFilter = filter.as_ptr();
    o.lpstrFile = file.as_mut_ptr();
    o.nMaxFile = file.len() as u32;
    o.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;
    if GetOpenFileNameW(&mut o) == 0 {
        return None;
    }
    let end = file.iter().position(|&c| c == 0).unwrap_or(0);
    Some(normalize_exe(&String::from_utf16_lossy(&file[..end]))).filter(|e| !e.is_empty())
}

// ---- drawing --------------------------------------------------------------------------

fn slider_rect(i: usize) -> Rect {
    Rect::new(28.0, 108.0 + 72.0 * i as f32, 439.0, 26.0)
}

unsafe fn paint(hwnd: HWND, scale: f32) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(hwnd, &mut r);
    let mem = CreateCompatibleDC(dc);
    let bitmap = CreateCompatibleBitmap(dc, r.right, r.bottom);
    let old = SelectObject(mem, bitmap);
    with(|a| ui(|u| draw(&Canvas::new(mem, scale), a, u)));
    BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
    SelectObject(mem, old);
    DeleteObject(bitmap);
    DeleteDC(mem);
    EndPaint(hwnd, &ps);
}

fn draw(c: &Canvas, a: &App, u: &mut Ui) {
    u.items.clear();
    c.clear(BG);
    c.text(28.0, 20.0, 26.0, true, FG, "KL0XColor");

    for (i, p) in PARAMS.iter().enumerate() {
        let r = slider_rect(i);
        let v = a.look.0[i];
        let x = c.text(r.x, r.y - 25.0, 15.0, true, FG, p.label);
        c.text(r.x + x + 10.0, r.y - 23.0, 13.0, false, MUTED, p.hint);
        let value = match i {
            0 => v.to_string(),
            1 | 4 => format!("{v}%"),
            2 => format!("{},{:02}", v / 100, v % 100),
            _ if v > 0 => format!("+{v}"),
            _ => v.to_string(),
        };
        c.text(r.x + r.w - c.width(&value, 15.0, true), r.y - 25.0, 15.0, true, FG, &value);
        c.gradient(Rect::new(r.x, r.y + 9.0, r.w, 8.0), 4.0, TRACKS[i]);
        let t = (v - p.min) as f32 / (p.max - p.min) as f32;
        let thumb = Rect::new(r.x + t * (r.w - 14.0), r.y + 1.0, 14.0, 24.0);
        c.fill(thumb, 6.0, BG, 255);
        c.fill(thumb.grow(-3.0), 3.0, 0xFFFFFF, 255);
        u.items.push((Item::Slider(i), r));
    }
    let x = button(c, u, Item::SaveMine, 28.0, 522.0, "Zapisz jako Moje", true);
    button(c, u, Item::Repair, x + 10.0, 522.0, "Napraw kolory", true);

    let state = match (a.on, a.engine.active) {
        (false, _) => "Wyłączone",
        (_, true) => "Włączone",
        _ => "Czeka na grę",
    };
    switch(c, u, Item::Power, 746.0, 28.0, a.on, state, true);

    for i in 0..=PRESETS.len() {
        let (name, look) = PRESETS.get(i).map_or(("Moje", a.mine), |p| (p.0, Some(p.1)));
        let r = Rect::new(509.0 + 132.0 * (i % 3) as f32, 82.0 + 100.0 * (i / 3) as f32, 122.0, 90.0);
        let item = Item::Preset(i);
        c.fill(r, 8.0, PANEL, 255);
        if look == Some(a.look) {
            c.outline(r.grow(-1.0), 7.0, 2.0, FG);
        } else if u.hover.as_ref() == Some(&item) {
            c.outline(r.grow(-1.0), 7.0, 2.0, 0x4A4D50);
        }
        c.gradient(Rect::new(r.x + 8.0, r.y + 8.0, r.w - 16.0, 46.0), 4.0, &swatch(&look.unwrap_or(PRESETS[0].1)));
        c.text(r.x + 12.0, r.y + 60.0, 14.0, false, if look.is_some() { FG } else { MUTED }, name);
        if look.is_none() {
            c.fill(r, 8.0, BG, 130);
        }
        u.items.push((item, r));
    }

    switch(c, u, Item::Autostart, 509.0, 398.0, a.autostart, "Uruchamiaj z Windowsem", false);
    switch(c, u, Item::GamesOnly, 509.0, 436.0, a.games_only, "Tylko w grach z listy", false);
    let mut x = button(c, u, Item::AddGame, 509.0, 476.0, "Dodaj grę", true) + 8.0;
    let mut y = 476.0;
    for (n, g) in a.games.iter().enumerate() {
        let text = format!("{g}  ×");
        if x + c.width(&text, 14.0, false) + 24.0 > 896.0 {
            x = 509.0;
            y += 38.0;
        }
        if y > 553.0 {
            // The rest stays reachable from the "Dodaj grę" menu.
            c.text(780.0, 442.0, 13.0, false, MUTED, &format!("i jeszcze {}", a.games.len() - n));
            break;
        }
        x = button(c, u, Item::Game(g.clone()), x, y, &text, true) + 8.0;
    }

    let hint = match &a.engine.warning {
        Some(w) => w.as_str(),
        None if a.engine.has_nvidia() => "Skrót w grze: Ctrl+Alt+F9. Zamknięcie okna chowa program obok zegara.",
        None => "Brak karty NVIDIA: żywość działa przez nasycenie. Skrót: Ctrl+Alt+F9.",
    };
    c.text(28.0, 596.0, 13.0, false, MUTED, hint);
    c.text(28.0, 615.0, 13.0, false, MUTED, &u.update_text.clone());
    let (can_check, can_install) = (u.can_check, u.can_install);
    let x = button(c, u, Item::CheckUpdate, 645.0, 598.0, "Sprawdź aktualizacje", can_check);
    button(c, u, Item::InstallUpdate, x + 10.0, 598.0, "Zaktualizuj", can_install);

    if let Some((_, r)) = u.focus.as_ref().and_then(|f| u.items.iter().find(|(i, _)| i == f)) {
        c.outline(r.grow(3.0), 8.0, 1.5, FG);
    }
}

/// Returns the right edge.
fn button(c: &Canvas, u: &mut Ui, item: Item, x: f32, y: f32, text: &str, on: bool) -> f32 {
    let r = Rect::new(x, y, c.width(text, 14.0, false) + 24.0, 33.0);
    let hot = on && u.hover.as_ref() == Some(&item);
    c.fill(r, 6.0, if hot { HOVER } else { BUTTON }, if on { 255 } else { 110 });
    c.text(x + 12.0, y + 7.0, 14.0, false, if on { FG } else { 0x6F7072 }, text);
    u.items.push((item, r));
    x + r.w
}

fn switch(c: &Canvas, u: &mut Ui, item: Item, x: f32, y: f32, on: bool, text: &str, bold: bool) {
    c.fill(Rect::new(x, y, 44.0, 24.0), 12.0, if on { GREEN } else { HOVER }, 255);
    c.fill(Rect::new(if on { x + 23.0 } else { x + 3.0 }, y + 3.0, 18.0, 18.0), 9.0, FG, 255);
    let size = if bold { 15.0 } else { 14.0 };
    let w = c.text(x + 54.0, y + if bold { 1.0 } else { 2.0 }, size, bold, FG, text);
    u.items.push((item, Rect::new(x, y, 54.0 + w, 24.0)));
}

/// A small scene run through the same maths as the screen.
fn swatch(look: &Look) -> Vec<u32> {
    const SCENE: [[f64; 3]; 5] = [[0.16, 0.24, 0.42], [0.30, 0.52, 0.68], [0.80, 0.52, 0.36], [0.66, 0.26, 0.28], [0.24, 0.42, 0.27]];
    let (s, tint) = (look.emulated_saturation(), look.tint());
    SCENE
        .iter()
        .map(|px| {
            let lum = px[0] * 0.2126 + px[1] * 0.7152 + px[2] * 0.0722;
            (0..3).fold(0, |acc, k| {
                let v = look.curve((lum + (px[k] - lum) * s).clamp(0.0, 1.0)) * tint[k];
                acc << 8 | (v * 255.0) as u32
            })
        })
        .collect()
}
