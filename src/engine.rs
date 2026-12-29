//! Changes the picture Windows sends to the monitors: gamma ramp, NVIDIA digital vibrance and the
//! full-screen colour matrix. Never touches any game process or file.
use crate::look::Look;
use crate::nvapi::{Display, NvApi};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::ptr::null;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
use windows_sys::Win32::UI::Magnification::*;

const RAMP: usize = 768;
type Ramp = Vec<u16>;

pub struct Engine {
    state_file: PathBuf,
    // What the screens looked like before us. Mirrored to disk so a crash can be undone.
    base_ramps: BTreeMap<String, Ramp>,
    base_vibrance: BTreeMap<String, i32>,
    applied: BTreeMap<String, Ramp>,
    mag_ready: bool,
    nv: Option<NvApi>,
    pub active: bool,
    /// Set when the last apply could not do everything that was asked for.
    pub warning: Option<String>,
}

impl Engine {
    pub fn new(state_file: PathBuf) -> Engine {
        let mut e = Engine {
            state_file,
            base_ramps: BTreeMap::new(),
            base_vibrance: BTreeMap::new(),
            applied: BTreeMap::new(),
            mag_ready: false,
            nv: NvApi::load(),
            active: false,
            warning: None,
        };
        if e.load_state() {
            // The previous run did not close cleanly: put the original picture back first.
            e.restore();
        }
        e
    }

    fn nv_displays(&self) -> Vec<Display> {
        self.nv.as_ref().map(|n| n.displays()).unwrap_or_default()
    }

    pub fn has_nvidia(&self) -> bool {
        !self.nv_displays().is_empty()
    }

    pub fn apply(&mut self, look: &Look) {
        self.warning = None;
        self.capture_baseline();
        self.active = true;

        for screen in screens() {
            let Some(base) = self.base_ramps.get(&screen) else {
                self.warning = Some("Ten ekran nie pozwala zmieniać krzywej kolorów.".into());
                continue;
            };
            match set_ramp_safely(&screen, base, &build_ramp(look, base)) {
                None => self.warning = Some("Windows odrzucił krzywą kolorów (sprawdź, czy HDR jest wyłączony).".into()),
                Some(s) if s < 1.0 => self.warning = Some(format!("Windows ograniczył to ustawienie do {:.0}%.", s * 100.0)),
                _ => {}
            }
            if let Some(now) = get_ramp(&screen) {
                self.applied.insert(screen, now);
            }
        }

        let displays = self.nv_displays();
        let saturation = if displays.is_empty() { look.emulated_saturation() } else { look.saturation() };
        if let Some(nv) = &self.nv {
            for d in &displays {
                if !nv.set_vibrance(d, look.0[0]) {
                    self.warning = Some("Sterownik NVIDIA odrzucił żywość.".into());
                }
            }
        }
        if !self.set_saturation(saturation) {
            self.warning = Some("Windows odrzucił nasycenie.".into());
        }
    }

    /// Puts back the exact picture from before `apply`.
    pub fn restore(&mut self) {
        for (screen, ramp) in &self.base_ramps {
            set_ramp(screen, ramp);
        }
        if let Some(nv) = &self.nv {
            for d in nv.displays() {
                if let Some(&level) = self.base_vibrance.get(&d.name) {
                    nv.set_vibrance(&d, level);
                }
            }
        }
        self.set_saturation(1.0);
        self.forget();
    }

    /// Factory colours, for when another program left the screen in a bad state.
    pub fn factory_reset(&mut self) {
        let linear: Ramp = (0..RAMP).map(|i| (i % 256 * 257) as u16).collect();
        for screen in screens() {
            set_ramp(&screen, &linear);
        }
        if let Some(nv) = &self.nv {
            for d in nv.displays() {
                nv.set_vibrance(&d, 50);
            }
        }
        self.set_saturation(1.0);
        self.forget();
    }

    /// True when a game or a mode change wiped our gamma ramp.
    pub fn was_overwritten(&self) -> bool {
        self.active
            && screens().iter().any(|s| match (get_ramp(s), self.applied.get(s)) {
                (Some(now), Some(ours)) => now.iter().zip(ours).any(|(a, b)| a.abs_diff(*b) > 600),
                (Some(_), None) => true,
                _ => false,
            })
    }

    /// Reads the live values back from Windows and the driver.
    pub fn diagnose(&self) -> String {
        let mut out = String::new();
        for s in screens() {
            let mid = get_ramp(&s).map_or("brak".into(), |r| format!("{}/{}/{}", r[128], r[384], r[640]));
            out += &format!("{s}  środek krzywej R/G/B: {mid}  (normalnie ok. 32896)\n");
        }
        if let Some(nv) = &self.nv {
            for d in nv.displays() {
                out += &format!("{}  żywość NVIDIA: {}  (normalnie 50)\n", d.name, nv.vibrance(&d).unwrap_or(-1));
            }
        }
        let mut m = MAGCOLOREFFECT { transform: [0.0; 25] };
        if self.mag_ready && unsafe { MagGetFullscreenColorEffect(&mut m) } != 0 {
            out += &format!("Macierz nasycenia, czerwony: {:.2}  (normalnie 1.00)", m.transform[0]);
        } else {
            out += "Macierz nasycenia: wyłączona";
        }
        out
    }

    fn set_saturation(&mut self, s: f64) -> bool {
        let neutral = (s - 1.0).abs() < 0.005;
        if neutral && !self.mag_ready {
            return true;
        }
        if !self.mag_ready {
            self.mag_ready = unsafe { MagInitialize() } != 0;
            if !self.mag_ready {
                return false;
            }
        }
        let s = if neutral { 1.0 } else { s };
        let mut m = MAGCOLOREFFECT { transform: [0.0; 25] };
        for (row, lum) in [0.2126, 0.7152, 0.0722].into_iter().enumerate() {
            for col in 0..3 {
                m.transform[row * 5 + col] = (lum * (1.0 - s) + if row == col { s } else { 0.0 }) as f32;
            }
        }
        m.transform[18] = 1.0;
        m.transform[24] = 1.0;
        let ok = unsafe { MagSetFullscreenColorEffect(&m) } != 0;
        if neutral {
            // Release the magnifier when it is not needed, so it costs games nothing.
            unsafe { MagUninitialize() };
            self.mag_ready = false;
        }
        ok
    }

    fn capture_baseline(&mut self) {
        let mut changed = false;
        for s in screens() {
            if !self.base_ramps.contains_key(&s) {
                if let Some(r) = get_ramp(&s) {
                    self.base_ramps.insert(s, r);
                    changed = true;
                }
            }
        }
        if let Some(nv) = &self.nv {
            for d in nv.displays() {
                if !self.base_vibrance.contains_key(&d.name) {
                    if let Some(v) = nv.vibrance(&d) {
                        self.base_vibrance.insert(d.name, v);
                        changed = true;
                    }
                }
            }
        }
        if changed {
            self.save_state();
        }
    }

    fn forget(&mut self) {
        self.active = false;
        self.warning = None;
        self.base_ramps.clear();
        self.base_vibrance.clear();
        self.applied.clear();
        let _ = std::fs::remove_file(&self.state_file);
    }

    fn save_state(&self) {
        let mut out = String::new();
        for (k, r) in &self.base_ramps {
            let nums: Vec<String> = r.iter().map(u16::to_string).collect();
            out += &format!("ramp|{k}|{}\n", nums.join(","));
        }
        for (k, v) in &self.base_vibrance {
            out += &format!("vib|{k}|{v}\n");
        }
        let _ = std::fs::write(&self.state_file, out);
    }

    fn load_state(&mut self) -> bool {
        let Ok(text) = std::fs::read_to_string(&self.state_file) else { return false };
        for line in text.lines() {
            let parts: Vec<&str> = line.split('|').collect();
            match parts[..] {
                ["vib", name, v] => {
                    if let Ok(v) = v.parse() {
                        self.base_vibrance.insert(name.into(), v);
                    }
                }
                ["ramp", name, nums] => {
                    let r: Ramp = nums.split(',').filter_map(|n| n.parse().ok()).collect();
                    if r.len() == RAMP {
                        self.base_ramps.insert(name.into(), r);
                    }
                }
                _ => {}
            }
        }
        true
    }
}

fn screens() -> Vec<String> {
    let mut list = Vec::new();
    for i in 0.. {
        let mut d: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        d.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(null(), i, &mut d, 0) } == 0 {
            break;
        }
        if d.StateFlags & 1 != 0 {
            // attached to the desktop
            let end = d.DeviceName.iter().position(|&c| c == 0).unwrap_or(32);
            list.push(String::from_utf16_lossy(&d.DeviceName[..end]));
        }
    }
    list
}

fn build_ramp(look: &Look, base: &[u16]) -> Ramp {
    let tint = look.tint();
    (0..RAMP)
        .map(|n| {
            let (c, i) = (n / 256, n % 256);
            // Look the result up in the original ramp so monitor calibration is kept.
            let pos = look.curve(i as f64 / 255.0) * tint[c] * 255.0;
            let lo = pos as usize;
            let (a, b) = (base[c * 256 + lo] as f64, base[c * 256 + (lo + 1).min(255)] as f64);
            (a + (b - a) * (pos - lo as f64)).round() as u16
        })
        .collect()
}

/// Windows refuses extreme ramps, so find the strongest version it accepts.
fn set_ramp_safely(screen: &str, from: &[u16], to: &[u16]) -> Option<f64> {
    if set_ramp(screen, to) {
        return Some(1.0);
    }
    let blend = |t: f64| -> Ramp { from.iter().zip(to).map(|(&a, &b)| (a as f64 + (b as f64 - a as f64) * t) as u16).collect() };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..6 {
        let mid = (lo + hi) / 2.0;
        if set_ramp(screen, &blend(mid)) { lo = mid } else { hi = mid }
    }
    set_ramp(screen, &blend(lo)).then_some(lo)
}

fn with_dc<T>(screen: &str, f: impl FnOnce(HDC) -> T) -> Option<T> {
    let name = crate::wide(screen);
    unsafe {
        let dc = CreateDCW(null(), name.as_ptr(), null(), null());
        if dc.is_null() {
            return None;
        }
        let r = f(dc);
        DeleteDC(dc);
        Some(r)
    }
}

fn get_ramp(screen: &str) -> Option<Ramp> {
    let mut r = vec![0u16; RAMP];
    let ok = with_dc(screen, |dc| unsafe { GetDeviceGammaRamp(dc, r.as_mut_ptr().cast()) != 0 })?;
    ok.then_some(r)
}

fn set_ramp(screen: &str, r: &[u16]) -> bool {
    debug_assert_eq!(r.len(), RAMP);
    with_dc(screen, |dc| unsafe { SetDeviceGammaRamp(dc, r.as_ptr().cast()) != 0 }).unwrap_or(false)
}
