//! Minimal NVAPI binding: digital vibrance only.
use std::ffi::c_void;
use std::mem::transmute;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

#[repr(C)]
struct DvcInfoEx {
    version: u32,
    current: i32,
    min: i32,
    max: i32,
    default: i32,
}

type Query = unsafe extern "C" fn(u32) -> *mut c_void;
type Init = unsafe extern "C" fn() -> i32;
type EnumDisplay = unsafe extern "C" fn(i32, *mut *mut c_void) -> i32;
type DisplayName = unsafe extern "C" fn(*mut c_void, *mut u8) -> i32;
type Dvc = unsafe extern "C" fn(*mut c_void, u32, *mut DvcInfoEx) -> i32;

pub struct NvApi {
    enum_display: EnumDisplay,
    name: DisplayName,
    get: Dvc,
    set: Dvc,
}

pub struct Display {
    handle: *mut c_void,
    pub name: String,
}

impl NvApi {
    pub fn load() -> Option<NvApi> {
        unsafe {
            let dll: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
            let module = LoadLibraryExW(dll.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if module.is_null() {
                return None;
            }
            let query: Query = transmute(GetProcAddress(module, c"nvapi_QueryInterface".as_ptr() as *const u8)?);
            let find = |id: u32| {
                let f = query(id);
                (!f.is_null()).then_some(f)
            };
            let init: Init = transmute(find(0x0150E828)?);
            let api = NvApi {
                enum_display: transmute::<*mut c_void, EnumDisplay>(find(0x9ABDD40D)?),
                name: transmute::<*mut c_void, DisplayName>(find(0x22A78B05)?),
                get: transmute::<*mut c_void, Dvc>(find(0x0E45002D)?),
                set: transmute::<*mut c_void, Dvc>(find(0x4A82C2B1)?),
            };
            (init() == 0).then_some(api)
        }
    }

    fn info(&self, d: &Display) -> Option<DvcInfoEx> {
        let version = std::mem::size_of::<DvcInfoEx>() as u32 | (1 << 16);
        let mut i = DvcInfoEx { version, current: 0, min: 0, max: 0, default: 0 };
        (unsafe { (self.get)(d.handle, 0, &mut i) } == 0).then_some(i)
    }

    pub fn displays(&self) -> Vec<Display> {
        let mut list = Vec::new();
        for i in 0..16 {
            let mut handle = std::ptr::null_mut();
            if unsafe { (self.enum_display)(i, &mut handle) } != 0 {
                break;
            }
            let mut name = [0u8; 64];
            if unsafe { (self.name)(handle, name.as_mut_ptr()) } != 0 {
                continue;
            }
            let end = name.iter().position(|&b| b == 0).unwrap_or(64);
            let d = Display { handle, name: String::from_utf8_lossy(&name[..end]).into_owned() };
            if self.info(&d).is_some() {
                list.push(d);
            }
        }
        list
    }

    /// 0..100 where 50 is the driver default.
    pub fn vibrance(&self, d: &Display) -> Option<i32> {
        self.info(d).map(|i| i.current)
    }

    pub fn set_vibrance(&self, d: &Display, level: i32) -> bool {
        let Some(mut i) = self.info(d) else { return false };
        if i.current == level {
            return true;
        }
        i.current = level.max(i.min).min(i.max);
        unsafe { (self.set)(d.handle, 0, &mut i) == 0 }
    }
}
