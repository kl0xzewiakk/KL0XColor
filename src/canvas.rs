//! Small GDI+ drawing layer. GDI+ is loaded only while the window is open.
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::HDC;

type Obj = *mut c_void;

#[repr(C)]
struct StartupInput {
    version: u32,
    callback: usize,
    no_thread: i32,
    no_codecs: i32,
}
#[repr(C)]
struct PointF(f32, f32);
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn grow(&self, d: f32) -> Rect {
        Rect::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const StartupInput, output: Obj) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateFromHDC(dc: HDC, g: *mut Obj) -> i32;
    fn GdipDeleteGraphics(g: Obj) -> i32;
    fn GdipSetSmoothingMode(g: Obj, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(g: Obj, mode: i32) -> i32;
    fn GdipSetTextRenderingHint(g: Obj, hint: i32) -> i32;
    fn GdipGraphicsClear(g: Obj, color: u32) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut Obj) -> i32;
    fn GdipCreateLineBrush(a: *const PointF, b: *const PointF, c1: u32, c2: u32, wrap: i32, brush: *mut Obj) -> i32;
    fn GdipSetLinePresetBlend(brush: Obj, colors: *const u32, positions: *const f32, count: i32) -> i32;
    fn GdipDeleteBrush(brush: Obj) -> i32;
    fn GdipCreatePath(fill: i32, path: *mut Obj) -> i32;
    fn GdipAddPathArc(path: Obj, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
    fn GdipClosePathFigure(path: Obj) -> i32;
    fn GdipDeletePath(path: Obj) -> i32;
    fn GdipFillPath(g: Obj, brush: Obj, path: Obj) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut Obj) -> i32;
    fn GdipDrawPath(g: Obj, pen: Obj, path: Obj) -> i32;
    fn GdipDeletePen(pen: Obj) -> i32;
    fn GdipCreateFontFamilyFromName(name: *const u16, collection: Obj, family: *mut Obj) -> i32;
    fn GdipDeleteFontFamily(family: Obj) -> i32;
    fn GdipCreateFont(family: Obj, size: f32, style: i32, unit: i32, font: *mut Obj) -> i32;
    fn GdipDeleteFont(font: Obj) -> i32;
    fn GdipStringFormatGetGenericTypographic(format: *mut Obj) -> i32;
    fn GdipDrawString(g: Obj, s: *const u16, len: i32, font: Obj, layout: *const Rect, format: Obj, brush: Obj) -> i32;
    fn GdipMeasureString(g: Obj, s: *const u16, len: i32, font: Obj, layout: *const Rect, format: Obj, bounds: *mut Rect, chars: *mut i32, lines: *mut i32) -> i32;
}

pub struct GdiPlus(usize);

impl GdiPlus {
    pub fn start() -> GdiPlus {
        let mut token = 0;
        let input = StartupInput { version: 1, callback: 0, no_thread: 0, no_codecs: 0 };
        unsafe { GdiplusStartup(&mut token, &input, null_mut()) };
        GdiPlus(token)
    }
}
impl Drop for GdiPlus {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.0) }
    }
}

/// Draws in 96-DPI units and scales to the monitor.
pub struct Canvas {
    g: Obj,
    scale: f32,
}

impl Canvas {
    pub fn new(dc: HDC, scale: f32) -> Canvas {
        let mut g = null_mut();
        unsafe {
            GdipCreateFromHDC(dc, &mut g);
            GdipSetSmoothingMode(g, 4);
            GdipSetPixelOffsetMode(g, 4);
            GdipSetTextRenderingHint(g, 5);
        }
        Canvas { g, scale }
    }

    pub fn clear(&self, color: u32) {
        unsafe { GdipGraphicsClear(self.g, 0xFF00_0000 | color) };
    }

    fn rounded(&self, r: Rect, radius: f32) -> Obj {
        let s = self.scale;
        let (x, y, w, h) = (r.x * s, r.y * s, r.w * s, r.h * s);
        let d = (radius * 2.0 * s).min(w).min(h).max(0.01);
        let mut p = null_mut();
        unsafe {
            GdipCreatePath(0, &mut p);
            GdipAddPathArc(p, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(p, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(p, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(p, x, y + h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(p);
        }
        p
    }

    fn fill_with(&self, r: Rect, radius: f32, brush: Obj) {
        let path = self.rounded(r, radius);
        unsafe {
            GdipFillPath(self.g, brush, path);
            GdipDeletePath(path);
            GdipDeleteBrush(brush);
        }
    }

    pub fn fill(&self, r: Rect, radius: f32, color: u32, alpha: u32) {
        let mut b = null_mut();
        unsafe { GdipCreateSolidFill(alpha << 24 | color, &mut b) };
        self.fill_with(r, radius, b);
    }

    /// Evenly spaced horizontal gradient.
    pub fn gradient(&self, r: Rect, radius: f32, colors: &[u32]) {
        let n = colors.len();
        let colors: Vec<u32> = colors.iter().map(|c| 0xFF00_0000 | c).collect();
        let stops: Vec<f32> = (0..n).map(|i| i as f32 / (n - 1) as f32).collect();
        // One pixel wider than the shape, so the tiling edge never shows.
        let (a, b) = (PointF(r.x * self.scale - 1.0, 0.0), PointF((r.x + r.w) * self.scale + 1.0, 0.0));
        let mut brush = null_mut();
        unsafe {
            GdipCreateLineBrush(&a, &b, colors[0], colors[n - 1], 0, &mut brush);
            GdipSetLinePresetBlend(brush, colors.as_ptr(), stops.as_ptr(), n as i32);
        }
        self.fill_with(r, radius, brush);
    }

    pub fn outline(&self, r: Rect, radius: f32, width: f32, color: u32) {
        let path = self.rounded(r, radius);
        let mut pen = null_mut();
        unsafe {
            GdipCreatePen1(0xFF00_0000 | color, width * self.scale, 2, &mut pen);
            GdipDrawPath(self.g, pen, path);
            GdipDeletePen(pen);
            GdipDeletePath(path);
        }
    }

    fn with_font<T>(&self, size: f32, bold: bool, f: impl FnOnce(Obj, Obj) -> T) -> T {
        let name = crate::wide(if bold { "Segoe UI Semibold" } else { "Segoe UI" });
        let (mut family, mut font, mut format) = (null_mut(), null_mut(), null_mut());
        unsafe {
            GdipCreateFontFamilyFromName(name.as_ptr(), null_mut(), &mut family);
            GdipCreateFont(family, size * self.scale, 0, 2, &mut font);
            GdipStringFormatGetGenericTypographic(&mut format);
            let r = f(font, format);
            GdipDeleteFont(font);
            GdipDeleteFontFamily(family);
            r
        }
    }

    pub fn width(&self, text: &str, size: f32, bold: bool) -> f32 {
        let s: Vec<u16> = text.encode_utf16().collect();
        let layout = Rect::new(0.0, 0.0, 9999.0, 999.0);
        let mut bounds = Rect::default();
        self.with_font(size, bold, |font, format| unsafe {
            GdipMeasureString(self.g, s.as_ptr(), s.len() as i32, font, &layout, format, &mut bounds, null_mut(), null_mut())
        });
        bounds.w / self.scale
    }

    /// Draws one line and returns its width.
    pub fn text(&self, x: f32, y: f32, size: f32, bold: bool, color: u32, text: &str) -> f32 {
        let s: Vec<u16> = text.encode_utf16().collect();
        let layout = Rect::new((x * self.scale).round(), (y * self.scale).round(), 9999.0, 999.0);
        let mut brush = null_mut();
        self.with_font(size, bold, |font, format| unsafe {
            GdipCreateSolidFill(0xFF00_0000 | color, &mut brush);
            GdipDrawString(self.g, s.as_ptr(), s.len() as i32, font, &layout, format, brush);
            GdipDeleteBrush(brush);
        });
        self.width(text, size, bold)
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe { GdipDeleteGraphics(self.g) };
    }
}
