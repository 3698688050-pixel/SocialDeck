//! One non-activating owned window per host. All HWNDs stay on the UI thread.
//! Paint only a synthetic tint. No browser surface, pixels or page data are read.
use crate::{deck::Frame, settings::Theme, Host, SettingsStore};
use std::{cell::Cell, ptr::null_mut, time::Instant};
use tauri::Manager;
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::Gdi::*,
        System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
        UI::WindowsAndMessaging::*,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Mode {
    Off,
    ShellBackdrop,
    NativeOverlay,
    LiquidGlass,
}

impl Mode {
    /// Called inside the same UI dispatch as the page swap. Repositioning a pane
    /// must not restart its clock. A failed effect never prevents a page commit.
    pub fn apply(self, host: &Host, target: Option<Frame>, entering: bool, rescale: bool) -> Self {
        match (self, target) {
            (Self::NativeOverlay | Self::LiquidGlass, Some(frame)) if entering => {
                if !start(host, frame, self == Self::LiquidGlass) {
                    return Self::ShellBackdrop;
                }
            }
            (Self::NativeOverlay | Self::LiquidGlass, Some(frame)) if rescale => resize(frame),
            _ => cancel(),
        }
        self
    }

    fn resolve(setting: &str, motion: bool, transparent: bool) -> Self {
        if setting == "liquid-glass" {
            return Self::LiquidGlass;
        }
        match (motion && transparent, setting) {
            (true, "native-overlay") => Self::NativeOverlay,
            (true, "shell-backdrop") => Self::ShellBackdrop,
            _ => Self::Off,
        }
    }

    pub fn current() -> Self {
        let default = if cfg!(feature = "smoke") {
            "native-overlay"
        } else {
            "liquid-glass"
        };
        let setting =
            std::env::var("SOCIALDECK_GLASS_TRANSITION").unwrap_or_else(|_| default.into());
        if setting == "liquid-glass" {
            return Self::LiquidGlass;
        }
        #[cfg(feature = "smoke")]
        if crate::smoke::glass_probe() {
            // Test the enabled path on machines with effects disabled, without changing Windows.
            return Self::resolve(&setting, true, true);
        }
        let mut motion = 0i32;
        let mut transparency = 0u32;
        let mut size = size_of::<u32>() as u32;
        // SAFETY: the two outputs are respectively BOOL and a size-checked REG_DWORD.
        unsafe {
            let animated = SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut motion as *mut i32).cast(),
                0,
            ) != 0
                && motion != 0;
            let enabled = RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                w!("EnableTransparency"),
                RRF_RT_REG_DWORD,
                null_mut(),
                (&mut transparency as *mut u32).cast(),
                &mut size,
            ) == 0
                && transparency != 0;
            Self::resolve(&setting, animated, enabled)
        }
    }
}

const CLASS: windows_sys::core::PCWSTR = w!("SocialDeck.PaneGlass");
const TIMER: usize = 1;
const STYLES: u32 = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
const DURATION_MS: u128 = 150; // rail.css --speed-highlightFadeOut
const LIQUID_DURATION_MS: u128 = 280; // Fluid deceleration sweep for liquid-glass mode

#[derive(Clone, Copy)]
struct Layer {
    owner: HWND,
    window: HWND,
    frame: Frame,
    light: bool,
    liquid: bool,
    start: Option<Instant>,
}

thread_local! {
    static LAYER: Cell<Option<Layer>> = const { Cell::new(None) };
}

#[cfg(feature = "smoke")]
pub fn active_window() -> Option<HWND> {
    LAYER.get().filter(|l| l.start.is_some()).map(|l| l.window)
}

fn opacity(ms: u128) -> u8 {
    let remaining = DURATION_MS.saturating_sub(ms);
    (54 * remaining * remaining).div_ceil(DURATION_MS * DURATION_MS) as u8
}

/// Smooth fluid envelope for liquid glass: gentle 12% attack, long expo tail.
fn liquid_envelope(t: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return 0.0;
    }
    if t < 0.12 {
        let u = t / 0.12;
        u * u * (3.0 - 2.0 * u)
    } else {
        let u = (t - 0.12) / 0.88;
        (1.0 - u).powf(2.4)
    }
}

impl Layer {
    fn create(owner: HWND) -> Option<HWND> {
        // SAFETY: private process class, static class name and callback. Windows destroys
        // the popup together with its owner. No pointer into Rust memory is retained.
        unsafe {
            let instance = GetWindowLongPtrW(owner, GWLP_HINSTANCE) as _;
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: CLASS,
                style: CS_HREDRAW | CS_VREDRAW,
                ..Default::default()
            };
            RegisterClassW(&class);
            let window = CreateWindowExW(
                STYLES,
                CLASS,
                null_mut(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                owner,
                null_mut(),
                instance,
                null_mut(),
            );
            (!window.is_null()).then_some(window)
        }
    }

    fn align(self) -> bool {
        let Frame {
            x,
            y,
            width,
            height,
        } = self.frame;
        let mut origin = POINT {
            x: x as i32,
            y: y as i32,
        };
        // SAFETY: client coordinates are already physical pixels from Layout::frame.
        unsafe {
            IsWindowVisible(self.owner) != 0
                && IsIconic(self.owner) == 0
                && ClientToScreen(self.owner, &mut origin) != 0
                && SetWindowPos(
                    self.window,
                    null_mut(),
                    origin.x,
                    origin.y,
                    width as i32,
                    height as i32,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                ) != 0
        }
    }

    fn render_liquid(self, t: f32) -> bool {
        let w = self.frame.width.max(1) as i32;
        let h = self.frame.height.max(1) as i32;
        let mut origin = POINT {
            x: self.frame.x as i32,
            y: self.frame.y as i32,
        };
        // SAFETY: screen coordinates checked via ClientToScreen; DIB and DC freed before return.
        unsafe {
            if IsWindowVisible(self.owner) == 0
                || IsIconic(self.owner) != 0
                || ClientToScreen(self.owner, &mut origin) == 0
            {
                return false;
            }
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return false;
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = null_mut();
            let dib = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if dib.is_null() || bits.is_null() {
                if !dib.is_null() {
                    DeleteObject(dib);
                }
                DeleteDC(dc);
                return false;
            }
            let old = SelectObject(dc, dib);
            let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (w * h) as usize);
            fill_liquid_glass(pixels, w as usize, h as usize, t, self.light);
            let size = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let ok = UpdateLayeredWindow(
                self.window,
                null_mut(),
                &origin,
                &size,
                dc,
                &src,
                0,
                &blend,
                ULW_ALPHA,
            ) != 0;
            SelectObject(dc, old);
            DeleteObject(dib);
            DeleteDC(dc);
            ok
        }
    }

    fn tick(self) {
        let Some(start) = self.start else { return };
        let elapsed_ms = start.elapsed().as_millis();
        if self.liquid {
            let t = (elapsed_ms as f32) / (LIQUID_DURATION_MS as f32);
            if t >= 1.0 || !self.render_liquid(t) {
                cancel();
            }
            return;
        }
        let alpha = opacity(elapsed_ms);
        // A late WM_TIMER always samples the latest transition. No frames are queued.
        if alpha == 0
            || unsafe { SetLayeredWindowAttributes(self.window, 0, alpha, LWA_ALPHA) } == 0
        {
            cancel();
        }
    }
}

/// Fast premultiplied BGRA liquid-glass synthesis using a 1D diagonal sheen LUT.
/// No pixels are read from the underlying webview.
fn fill_liquid_glass(pixels: &mut [u32], w: usize, h: usize, t: f32, light: bool) {
    let env = liquid_envelope(t);
    if env <= 0.002 || w < 4 || h < 4 {
        pixels.fill(0);
        return;
    }

    // Diagonal sweep position travels smoothly from -0.25 to 1.25.
    let ease_t = 1.0 - (1.0 - t).powi(3);
    let sweep_center = -0.25 + 1.50 * ease_t;
    let sweep_half = 0.24_f32;
    let diag_len = (w + h) as f32;
    let inv_diag = 1.0 / diag_len.max(1.0);

    // Theme glass base + sheen dispersion colors.
    let (base_r, base_g, base_b, base_a) = if light {
        (244.0_f32, 249.0_f32, 255.0_f32, 86.0 * env)
    } else {
        (24.0_f32, 28.0_f32, 40.0_f32, 92.0 * env)
    };
    let (sheen_r, sheen_g, sheen_b, sheen_a) = if light {
        (255.0_f32, 255.0_f32, 255.0_f32, 96.0 * env)
    } else {
        (162.0_f32, 188.0_f32, 255.0_f32, 72.0 * env)
    };
    let (disp_r, disp_g, disp_b) = if light {
        (190.0_f32, 232.0_f32, 245.0_f32)
    } else {
        (98.0_f32, 114.0_f32, 230.0_f32)
    };

    // Precompute 1D diagonal sheen LUT for O(w+h) trig work.
    let lut_len = w + h;
    let mut lut_r = Vec::with_capacity(lut_len);
    let mut lut_g = Vec::with_capacity(lut_len);
    let mut lut_b = Vec::with_capacity(lut_len);
    let mut lut_a = Vec::with_capacity(lut_len);
    for d in 0..lut_len {
        let u = d as f32 * inv_diag;
        let dist = u - sweep_center;
        let norm = dist / sweep_half;
        let band = if norm.abs() < 1.0 {
            let c = (norm * std::f32::consts::FRAC_PI_2).cos();
            c * c
        } else {
            0.0
        };
        // Subtle prismatic tint slightly offset on the trailing/leading edge.
        let disp = if (norm - 0.35).abs() < 0.65 {
            let c = ((norm - 0.35) / 0.65 * std::f32::consts::FRAC_PI_2).cos();
            c * c * 0.38
        } else {
            0.0
        };
        let a = (base_a + sheen_a * band + 26.0 * disp * env).clamp(0.0, 220.0);
        let af = a / 255.0;
        let r =
            (base_r * (1.0 - band) + sheen_r * band + (disp_r - base_r) * disp).clamp(0.0, 255.0);
        let g =
            (base_g * (1.0 - band) + sheen_g * band + (disp_g - base_g) * disp).clamp(0.0, 255.0);
        let b =
            (base_b * (1.0 - band) + sheen_b * band + (disp_b - base_b) * disp).clamp(0.0, 255.0);
        lut_r.push((r * af).round() as u32);
        lut_g.push((g * af).round() as u32);
        lut_b.push((b * af).round() as u32);
        lut_a.push(a.round() as u32);
    }

    // Specular rim highlight color (premultiplied).
    let rim_a = (135.0 * env).round().clamp(0.0, 200.0) as u32;
    let rim_soft_a = (72.0 * env).round().clamp(0.0, 140.0) as u32;
    let pack = |r: u32, g: u32, b: u32, a: u32| (a << 24) | (r << 16) | (g << 8) | b;
    let rim_top = if light {
        pack(rim_a, rim_a, rim_a, rim_a)
    } else {
        pack((rim_a * 225) / 255, (rim_a * 235) / 255, rim_a, rim_a)
    };
    let rim_soft = if light {
        pack(rim_soft_a, rim_soft_a, rim_soft_a, rim_soft_a)
    } else {
        pack(
            (rim_soft_a * 170) / 255,
            (rim_soft_a * 185) / 255,
            rim_soft_a,
            rim_soft_a,
        )
    };

    let radius = 14usize.min(w / 8).min(h / 8);
    let r2 = (radius * radius) as i32;
    let r_inner2 = ((radius.saturating_sub(2)) * (radius.saturating_sub(2))) as i32;

    for y in 0..h {
        let row = &mut pixels[y * w..(y + 1) * w];
        let is_top = y < 2;
        let is_bottom = y >= h - 1;
        for (x, out) in row.iter_mut().enumerate() {
            // Rounded-corner mask with 2px rim check.
            let cx = if x < radius {
                Some(radius - 1 - x)
            } else if x >= w - radius {
                Some(x - (w - radius))
            } else {
                None
            };
            let cy = if y < radius {
                Some(radius - 1 - y)
            } else if y >= h - radius {
                Some(y - (h - radius))
            } else {
                None
            };
            if let (Some(dx), Some(dy)) = (cx, cy) {
                let dist2 = (dx * dx + dy * dy) as i32;
                if dist2 > r2 {
                    *out = 0;
                    continue;
                }
                if dist2 >= r_inner2 {
                    *out = if y < radius { rim_top } else { rim_soft };
                    continue;
                }
            }
            if is_top || x < 2 {
                *out = rim_top;
            } else if is_bottom || x >= w - 1 {
                *out = rim_soft;
            } else {
                let d = x + y;
                *out = pack(lut_r[d], lut_g[d], lut_b[d], lut_a[d]);
            }
        }
    }
}

pub fn cancel() {
    let Some(mut layer) = LAYER.get().filter(|l| l.start.is_some()) else {
        return;
    };
    layer.start = None;
    LAYER.set(Some(layer));
    // SAFETY: UI thread, same owned popup. Hiding never restores or takes focus.
    unsafe {
        KillTimer(layer.window, TIMER);
        ShowWindow(layer.window, SW_HIDE);
    }
}

pub fn follow_owner() {
    if let Some(layer) = LAYER.get().filter(|l| l.start.is_some()) {
        if layer.liquid {
            let t = layer.start.unwrap().elapsed().as_millis() as f32 / LIQUID_DURATION_MS as f32;
            if t >= 1.0 || !layer.render_liquid(t) {
                cancel();
            }
        } else if !layer.align() {
            cancel();
        }
    }
}

fn resize(frame: Frame) {
    let Some(mut layer) = LAYER.get().filter(|l| l.start.is_some()) else {
        return;
    };
    layer.frame = frame;
    LAYER.set(Some(layer));
    follow_owner();
}

fn start(host: &Host, frame: Frame, liquid: bool) -> bool {
    let Ok(handle) = host.hwnd() else {
        return false;
    };
    let owner = handle.0;
    let existing = LAYER.get().filter(|l| l.owner == owner);
    let Some(window) = existing.map(|l| l.window).or_else(|| Layer::create(owner)) else {
        return false;
    };
    let light = match host
        .state::<SettingsStore>()
        .current()
        .unwrap_or_default()
        .theme
    {
        Theme::System => matches!(host.theme(), Ok(tauri::Theme::Light)),
        Theme::Light => true,
        Theme::Dark => false,
    };
    let layer = Layer {
        owner,
        window,
        frame,
        light,
        liquid,
        start: Some(Instant::now()),
    };
    LAYER.set(Some(layer));
    // SAFETY: UI thread layered popup. Never steals focus or blocks input.
    unsafe {
        if liquid {
            if !layer.render_liquid(0.0) || SetTimer(window, TIMER, 16, None) == 0 {
                cancel();
                return false;
            }
            if IsWindowVisible(window) == 0 {
                ShowWindow(window, SW_SHOWNOACTIVATE);
            }
            return true;
        }
        if !layer.align()
            || SetLayeredWindowAttributes(window, 0, opacity(0), LWA_ALPHA) == 0
            || SetTimer(window, TIMER, 15, None) == 0
        {
            cancel();
            return false;
        }
        if existing.is_none_or(|l| l.light != light) {
            InvalidateRect(window, null_mut(), 0);
        }
        if IsWindowVisible(window) == 0 {
            ShowWindow(window, SW_SHOWNOACTIVATE);
        }
        UpdateWindow(window);
    }
    true
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            cancel();
            DefWindowProcW(hwnd, msg, w, l)
        }
        WM_ERASEBKGND => 1,
        WM_TIMER if w == TIMER => {
            if let Some(layer) = LAYER.get().filter(|layer| layer.window == hwnd) {
                layer.tick();
            }
            0
        }
        WM_PAINT => {
            if LAYER.get().is_some_and(|layer| !layer.liquid) {
                paint(hwnd, LAYER.get().is_some_and(|layer| layer.light));
            } else {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
            }
            0
        }
        WM_NCDESTROY => {
            LAYER.set(None);
            DefWindowProcW(hwnd, msg, w, l)
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

unsafe fn paint(hwnd: HWND, light: bool) {
    // Match rail.css level 3 → level 0. The 1px rim is inside the native page,
    // leaving the shell's 3px focus stroke unobscured.
    let (top, bottom) = match light {
        true => ([255, 255, 255], [237, 243, 246]),
        false => ([25, 26, 27], [8, 9, 10]),
    };
    let vertex = |x, y, [r, g, b]: [u16; 3]| TRIVERTEX {
        x,
        y,
        Red: r << 8,
        Green: g << 8,
        Blue: b << 8,
        Alpha: 0,
    };
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut rect = RECT::default();
    GetClientRect(hwnd, &mut rect);
    let points = [vertex(0, 0, top), vertex(rect.right, rect.bottom, bottom)];
    let mesh = GRADIENT_RECT {
        UpperLeft: 0,
        LowerRight: 1,
    };
    GdiGradientFill(
        dc,
        points.as_ptr(),
        2,
        (&mesh as *const GRADIENT_RECT).cast(),
        1,
        GRADIENT_FILL_RECT_V,
    );
    FrameRect(dc, &rect, GetStockObject(WHITE_BRUSH));
    EndPaint(hwnd, &ps);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_preferences_veto_both_materials() {
        for name in ["native-overlay", "shell-backdrop"] {
            assert_eq!(Mode::resolve(name, false, true), Mode::Off);
            assert_eq!(Mode::resolve(name, true, false), Mode::Off);
        }
        assert_eq!(Mode::resolve("off", true, true), Mode::Off);
        assert_eq!(Mode::resolve("unknown", true, true), Mode::Off);
        assert_eq!(
            Mode::resolve("native-overlay", true, true),
            Mode::NativeOverlay
        );
        assert_eq!(
            Mode::resolve("shell-backdrop", true, true),
            Mode::ShellBackdrop
        );
        assert_eq!(
            Mode::resolve("liquid-glass", false, false),
            Mode::LiquidGlass
        );
    }

    #[test]
    fn tint_stays_translucent_and_expires_even_after_a_late_tick() {
        assert!(opacity(0) <= 55);
        assert!((1..=150).all(|t| opacity(t) <= opacity(t - 1)));
        assert!(opacity(149) > 0);
        assert_eq!(opacity(150), 0);
        assert_eq!(opacity(u128::MAX), 0);
        assert_eq!(liquid_envelope(0.0), 0.0);
        assert!(liquid_envelope(0.12) > 0.9);
        assert_eq!(liquid_envelope(1.0), 0.0);
    }
}
