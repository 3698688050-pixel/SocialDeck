//! One non-activating owned window per host. All HWNDs stay on the UI thread.
//! Paint only a synthetic tint. No browser surface, pixels or page data are read.
use crate::{deck::Frame, settings::Theme, Host, SettingsStore};
use std::{
    cell::{Cell, RefCell},
    ptr::null_mut,
    sync::atomic::{AtomicU8, Ordering},
    time::Instant,
};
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
    pub fn apply(
        self,
        host: &Host,
        target: Option<Frame>,
        entering: bool,
        rescale: bool,
        hold_until_loaded: bool,
    ) -> Self {
        match (self, target) {
            (Self::NativeOverlay | Self::LiquidGlass, Some(frame)) if entering => {
                if !start(host, frame, self == Self::LiquidGlass, hold_until_loaded) {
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

    fn code(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::ShellBackdrop => 1,
            Self::NativeOverlay => 2,
            Self::LiquidGlass => 3,
        }
    }

    fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Off),
            1 => Some(Self::ShellBackdrop),
            2 => Some(Self::NativeOverlay),
            3 => Some(Self::LiquidGlass),
            _ => None,
        }
    }

    /// Re-resolve the mode after a Windows setting or theme change.
    pub fn invalidate() {
        MODE_CACHE.store(NONE_CODE, Ordering::Relaxed);
    }

    /// Resolving used to read the environment plus the registry and call
    /// `SystemParametersInfoW` on every switch. Cache it; `invalidate` drops it.
    pub fn current() -> Self {
        if let Some(mode) = Self::from_code(MODE_CACHE.load(Ordering::Relaxed)) {
            return mode;
        }
        let mode = Self::resolve_current();
        MODE_CACHE.store(mode.code(), Ordering::Relaxed);
        mode
    }

    fn resolve_current() -> Self {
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

const NONE_CODE: u8 = 0xff;
static MODE_CACHE: AtomicU8 = AtomicU8::new(NONE_CODE);

const CLASS: windows_sys::core::PCWSTR = w!("SocialDeck.PaneGlass");
const TIMER: usize = 1;
const STYLES: u32 = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
const DURATION_MS: u128 = 150; // rail.css --speed-highlightFadeOut
const LIQUID_DURATION_MS: u128 = 950; // Slower liquid-glass sweep for already-loaded tabs
const LIQUID_SWEEP_MS: f32 = 700.0; // One-way sheen pass; full ping-pong round-trip is 1.4s
const LIQUID_FADE_OUT_MS: u128 = 380; // Gentle fade-out after page load completes
const LIQUID_MAX_HOLD_MS: u128 = 12_000; // Safety ceiling so a stalled page never stays dimmed
const LIQUID_TIMER_MS: u32 = 28; // ~36 fps to avoid starving WebView2/UI thread during heavy SPAs

#[derive(Clone, Copy)]
struct Layer {
    owner: HWND,
    window: HWND,
    frame: Frame,
    light: bool,
    liquid: bool,
    hold_until_loaded: bool,
    start: Option<Instant>,
    ending_since: Option<Instant>,
}

thread_local! {
    static LAYER: Cell<Option<Layer>> = const { Cell::new(None) };
    static SURFACE: RefCell<Option<SurfaceCache>> = const { RefCell::new(None) };
}

/// One pre-packed BGRA word per diagonal index. Storing the already-packed word
/// lets non-corner rows become a single `copy_from_slice` (memcpy) instead of a
/// per-pixel bounds-checked load + shift/or across four separate Vecs.
struct SheenLut {
    packed: Vec<u32>,
}

impl SheenLut {
    fn new() -> Self {
        Self { packed: Vec::new() }
    }

    fn prepare(&mut self, len: usize) {
        self.packed.clear();
        self.packed.reserve(len);
    }
}

/// Reusable offscreen DIBSection and LUT backing buffer for the UI-thread layered overlay.
/// Avoids per-frame GDI object and heap allocations while heavy SPAs share the UI thread.
struct SurfaceCache {
    dc: HDC,
    dib: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    width: i32,
    height: i32,
    lut: SheenLut,
}

impl SurfaceCache {
    unsafe fn create(width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let _ = (width as usize).checked_mul(height as usize)?;
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top-down DIB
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
            return None;
        }
        let old = SelectObject(dc, dib);
        Some(Self {
            dc,
            dib,
            old,
            bits: bits.cast::<u32>(),
            width,
            height,
            lut: SheenLut::new(),
        })
    }
}

impl Drop for SurfaceCache {
    fn drop(&mut self) {
        // SAFETY: created on this UI thread and released before thread teardown or resize.
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.dib);
            DeleteDC(self.dc);
        }
    }
}

fn clear_surface_cache() {
    SURFACE.with(|slot| {
        // A layered-window update can re-enter the window procedure.
        if let Ok(mut cache) = slot.try_borrow_mut() {
            cache.take();
        }
    });
}

#[cfg(feature = "smoke")]
pub fn active_window() -> Option<HWND> {
    LAYER.get().filter(|l| l.start.is_some()).map(|l| l.window)
}

fn opacity(ms: u128) -> u8 {
    let remaining = DURATION_MS.saturating_sub(ms);
    (54 * remaining * remaining).div_ceil(DURATION_MS * DURATION_MS) as u8
}

/// Smooth fluid envelope for liquid glass: gentle 15% attack, slow smooth tail.
fn liquid_envelope(t: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return 0.0;
    }
    if t < 0.15 {
        let u = t / 0.15;
        u * u * (3.0 - 2.0 * u)
    } else {
        let u = (t - 0.15) / 0.85;
        (1.0 - u).powf(1.85)
    }
}

/// Compute `(envelope, sweep_phase)` where `sweep_phase` smoothly ping-pongs in `0.0..=1.0`.
fn liquid_motion(
    elapsed_ms: u128,
    hold_until_loaded: bool,
    ending_elapsed_ms: Option<u128>,
) -> Option<(f32, f32)> {
    let sweep_phase =
        0.5 - 0.5 * ((elapsed_ms as f32 / LIQUID_SWEEP_MS) * std::f32::consts::PI).cos();
    if hold_until_loaded {
        if let Some(fade_ms) = ending_elapsed_ms {
            if fade_ms >= LIQUID_FADE_OUT_MS {
                return None;
            }
            let u = fade_ms as f32 / LIQUID_FADE_OUT_MS as f32;
            return Some(((1.0 - u).powf(2.0), sweep_phase));
        }
        if elapsed_ms >= LIQUID_MAX_HOLD_MS {
            return None;
        }
        let attack = if elapsed_ms < 180 {
            let u = elapsed_ms as f32 / 180.0;
            u * u * (3.0 - 2.0 * u)
        } else {
            1.0
        };
        // Subtle breathing pulse while waiting for the page to finish loading.
        let pulse =
            0.78 + 0.22 * (0.5 + 0.5 * ((elapsed_ms as f32 / 900.0) * std::f32::consts::PI).cos());
        return Some((attack * pulse, sweep_phase));
    }
    let t = (elapsed_ms as f32) / (LIQUID_DURATION_MS as f32);
    if t >= 1.0 {
        return None;
    }
    Some((liquid_envelope(t), sweep_phase))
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

    fn render_liquid(self, env: f32, sweep_phase: f32) -> bool {
        let w = self.frame.width.max(1) as i32;
        let h = self.frame.height.max(1) as i32;
        let mut origin = POINT {
            x: self.frame.x as i32,
            y: self.frame.y as i32,
        };
        // SAFETY: screen coordinates checked via ClientToScreen; SurfaceCache stays on this UI thread.
        unsafe {
            if IsWindowVisible(self.owner) == 0
                || IsIconic(self.owner) != 0
                || ClientToScreen(self.owner, &mut origin) == 0
            {
                return false;
            }
            SURFACE.with(|slot| {
                // Moving the host during UpdateLayeredWindow can re-enter the UI.
                let Ok(mut guard) = slot.try_borrow_mut() else {
                    return false;
                };
                if !guard
                    .as_ref()
                    .is_some_and(|c| c.width == w && c.height == h)
                {
                    // No stale surface is usable at the new size. Drop its DIB
                    // before allocating the next one, not after the RHS returns.
                    drop(guard.take());
                    *guard = SurfaceCache::create(w, h);
                }
                let Some(cache) = guard.as_mut() else {
                    return false;
                };
                let len = (w as usize) * (h as usize);
                let pixels = std::slice::from_raw_parts_mut(cache.bits, len);
                fill_liquid_glass(
                    pixels,
                    w as usize,
                    h as usize,
                    env,
                    sweep_phase,
                    self.light,
                    &mut cache.lut,
                );
                let size = SIZE { cx: w, cy: h };
                let src = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                UpdateLayeredWindow(
                    self.window,
                    null_mut(),
                    &origin,
                    &size,
                    cache.dc,
                    &src,
                    0,
                    &blend,
                    ULW_ALPHA,
                ) != 0
            })
        }
    }

    fn tick(self) {
        let Some(start) = self.start else { return };
        let now = Instant::now();
        let elapsed_ms = now.saturating_duration_since(start).as_millis();
        if self.liquid {
            let ending_ms = self
                .ending_since
                .map(|end| now.saturating_duration_since(end).as_millis());
            let Some((env, sweep_phase)) =
                liquid_motion(elapsed_ms, self.hold_until_loaded, ending_ms)
            else {
                cancel();
                return;
            };
            if !self.render_liquid(env, sweep_phase) {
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
fn fill_liquid_glass(
    pixels: &mut [u32],
    w: usize,
    h: usize,
    env: f32,
    sweep_phase: f32,
    light: bool,
    lut: &mut SheenLut,
) {
    if env <= 0.002 || w < 4 || h < 4 {
        pixels.fill(0);
        return;
    }

    // Diagonal sheen glides back and forth across the pane.
    let sweep_center = -0.15 + 1.30 * sweep_phase;
    let sweep_half = 0.28_f32;
    let diag_len = (w + h) as f32;
    let inv_diag = 1.0 / diag_len.max(1.0);

    // Dimmer, softer smoked-glass base and gentle reflection highlight.
    let (base_r, base_g, base_b, base_a) = if light {
        (182.0_f32, 194.0_f32, 206.0_f32, 62.0 * env)
    } else {
        (12.0_f32, 15.0_f32, 22.0_f32, 68.0 * env)
    };
    let (sheen_r, sheen_g, sheen_b, sheen_a) = if light {
        (228.0_f32, 236.0_f32, 244.0_f32, 46.0 * env)
    } else {
        (108.0_f32, 124.0_f32, 158.0_f32, 44.0 * env)
    };
    let (disp_r, disp_g, disp_b) = if light {
        (156.0_f32, 188.0_f32, 204.0_f32)
    } else {
        (68.0_f32, 82.0_f32, 156.0_f32)
    };

    // Precompute 1D diagonal sheen LUT for O(w+h) trig work.
    let pack = |r: u32, g: u32, b: u32, a: u32| (a << 24) | (r << 16) | (g << 8) | b;
    let lut_len = w + h;
    lut.prepare(lut_len);
    let base_af = base_a / 255.0;
    let background = pack(
        (base_r * base_af).round() as u32,
        (base_g * base_af).round() as u32,
        (base_b * base_af).round() as u32,
        base_a.round() as u32,
    );
    for d in 0..lut_len {
        let u = d as f32 * inv_diag;
        let dist = u - sweep_center;
        let norm = dist / sweep_half;
        // Outside the sweep both highlight terms are zero.
        if norm.abs() >= 1.0 {
            lut.packed.push(background);
            continue;
        }
        let c = (norm * std::f32::consts::FRAC_PI_2).cos();
        let band = c * c;
        // Subtle prismatic tint slightly offset on the trailing/leading edge.
        let disp = if (norm - 0.35).abs() < 0.65 {
            let c = ((norm - 0.35) / 0.65 * std::f32::consts::FRAC_PI_2).cos();
            c * c * 0.24
        } else {
            0.0
        };
        let a = (base_a + sheen_a * band + 16.0 * disp * env).clamp(0.0, 148.0);
        let af = a / 255.0;
        let r =
            (base_r * (1.0 - band) + sheen_r * band + (disp_r - base_r) * disp).clamp(0.0, 255.0);
        let g =
            (base_g * (1.0 - band) + sheen_g * band + (disp_g - base_g) * disp).clamp(0.0, 255.0);
        let b =
            (base_b * (1.0 - band) + sheen_b * band + (disp_b - base_b) * disp).clamp(0.0, 255.0);
        lut.packed.push(pack(
            (r * af).round() as u32,
            (g * af).round() as u32,
            (b * af).round() as u32,
            a.round() as u32,
        ));
    }

    // Soft specular rim highlight color (premultiplied), dimmed to avoid harsh flashes.
    let rim_a = (84.0 * env).round().clamp(0.0, 128.0) as u32;
    let rim_soft_a = (40.0 * env).round().clamp(0.0, 80.0) as u32;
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

    for (y, row) in pixels.chunks_exact_mut(w).take(h).enumerate() {
        let edge = y.min(h - 1 - y);
        let rounded = edge < radius;
        // Preserve the original straight-row rule even for very small panes.
        row[..2].fill(rim_top);
        if rounded && y < 2 {
            row[2..].fill(rim_top);
        } else if rounded && y == h - 1 {
            row[2..].fill(rim_soft);
        } else {
            row[2..w - 1].copy_from_slice(&lut.packed[y + 2..y + w - 1]);
            row[w - 1] = rim_soft;
        }
        if !rounded {
            continue;
        }

        // Only the two short edge spans need the mask. Mirror them and
        // leave the already copied interior untouched.
        let dy = radius - 1 - edge;
        let rim = if y < radius { rim_top } else { rim_soft };
        for x in 0..radius {
            let dx = radius - 1 - x;
            let dist2 = (dx * dx + dy * dy) as i32;
            if dist2 < r_inner2 {
                break;
            }
            let color = if dist2 > r2 { 0 } else { rim };
            row[x] = color;
            row[w - 1 - x] = color;
        }
    }
}

pub fn cancel() {
    let Some(mut layer) = LAYER.get().filter(|l| l.start.is_some()) else {
        return;
    };
    layer.start = None;
    layer.ending_since = None;
    LAYER.set(Some(layer));
    // SAFETY: UI thread, same owned popup. Hiding never restores or takes focus.
    unsafe {
        KillTimer(layer.window, TIMER);
        ShowWindow(layer.window, SW_HIDE);
    }
    // Reuse the DIB between frames, but not for the entire app lifetime.
    if layer.liquid {
        clear_surface_cache();
    }
}

pub fn finish_loading() {
    let Some(mut layer) = LAYER.get().filter(|l| {
        l.start.is_some() && l.liquid && l.hold_until_loaded && l.ending_since.is_none()
    }) else {
        return;
    };
    layer.ending_since = Some(Instant::now());
    LAYER.set(Some(layer));
}

pub fn follow_owner() {
    // WM_MOVE may arrive much faster than the animation timer. Reposition
    // the existing layered window; only the timer needs to advance the sheen.
    if let Some(layer) = LAYER.get().filter(|l| l.start.is_some()) {
        if !layer.align() {
            cancel();
        }
    }
}

fn resize(frame: Frame) {
    let Some(mut layer) = LAYER.get().filter(|l| l.start.is_some()) else {
        return;
    };
    let changed = (layer.frame.width, layer.frame.height) != (frame.width, frame.height);
    layer.frame = frame;
    LAYER.set(Some(layer));
    if layer.liquid && changed {
        layer.tick();
    } else {
        follow_owner();
    }
}

fn start(host: &Host, frame: Frame, liquid: bool, hold_until_loaded: bool) -> bool {
    let Ok(handle) = host.hwnd() else {
        return false;
    };
    let owner = handle.0;
    // Never create a layered window or query theme data for a hidden/minimized host.
    // SAFETY: called on the owning UI thread with the host's HWND.
    if unsafe { IsWindowVisible(owner) == 0 || IsIconic(owner) != 0 } {
        cancel();
        return false;
    }
    let existing = LAYER.get().filter(|l| l.owner == owner);
    // A burst of warm selections in the same pane shares the current animation.
    // Don't redraw a full-size first frame or reset its timer on every click.
    if liquid
        && !hold_until_loaded
        && existing.is_some_and(|l| {
            l.liquid
                && !l.hold_until_loaded
                && l.frame == frame
                && l.start
                    .is_some_and(|start| start.elapsed().as_millis() < LIQUID_DURATION_MS)
        })
    {
        return true;
    }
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
        hold_until_loaded: liquid && hold_until_loaded,
        start: Some(Instant::now()),
        ending_since: None,
    };
    LAYER.set(Some(layer));
    // SAFETY: UI thread layered popup. Never steals focus or blocks input.
    unsafe {
        if liquid {
            if !layer.render_liquid(0.18, 0.0)
                || SetTimer(window, TIMER, LIQUID_TIMER_MS, None) == 0
            {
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
            Mode::invalidate();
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
            if LAYER.get().is_some_and(|l| l.window == hwnd) {
                clear_surface_cache();
            }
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
        assert!(liquid_envelope(0.15) > 0.9);
        assert_eq!(liquid_envelope(1.0), 0.0);
        let (env_wait, sweep_a) = liquid_motion(350, true, None).unwrap();
        let (_, sweep_b) = liquid_motion(700, true, None).unwrap();
        let (_, sweep_c) = liquid_motion(1400, true, None).unwrap();
        assert!(env_wait > 0.7 && env_wait <= 1.0);
        assert!(sweep_b > sweep_a && sweep_c < sweep_b);
        assert!(liquid_motion(1000, true, Some(LIQUID_FADE_OUT_MS)).is_none());
    }

    #[test]
    fn liquid_glass_edges_match_the_reference_mask() {
        let mut lut = SheenLut::new();
        for (w, h) in [
            (4, 4),
            (9, 15),
            (16, 18),
            (93, 53),
            (151, 121),
            (1920, 1080),
        ] {
            let mut buf = vec![0; w * h];
            fill_liquid_glass(&mut buf, w, h, 1.0, 0.57, true, &mut lut);
            let r = 14usize.min(w / 8).min(h / 8);
            for y in 0..h {
                let ey = y.min(h - 1 - y);
                for x in 0..w {
                    let ex = x.min(w - 1 - x);
                    let dist = if ey < r && ex < r {
                        Some((r - 1 - ex).pow(2) + (r - 1 - ey).pow(2))
                    } else {
                        None
                    };
                    let expected = match dist {
                        Some(d) if d > r * r => 0,
                        Some(d) if d >= r.saturating_sub(2).pow(2) => {
                            if y < r {
                                0x54545454
                            } else {
                                0x28282828
                            }
                        }
                        _ if x < 2 || (ey < r && y < 2) => 0x54545454,
                        _ if x == w - 1 || (ey < r && y == h - 1) => 0x28282828,
                        _ => lut.packed[x + y],
                    };
                    assert_eq!(buf[y * w + x], expected, "at {x},{y} in {w}x{h}");
                }
            }
        }
    }

    #[test]
    fn liquid_glass_fast_path_reuses_lut_and_clips_corners() {
        let mut lut = SheenLut::new();
        let (w, h) = (64usize, 64usize);
        let mut buf = vec![0xdead_beef_u32; w * h];
        fill_liquid_glass(&mut buf, w, h, 0.85, 0.5, false, &mut lut);
        assert_eq!(buf[0], 0);
        assert_eq!(buf[w - 1], 0);
        let mid = (h / 2) * w;
        assert_eq!(buf[mid], buf[mid + 1]);
        assert_ne!(buf[mid + w / 2], 0);
        assert_ne!(buf[mid + w / 2], 0xdead_beef_u32);
        let cap = lut.packed.capacity();
        fill_liquid_glass(&mut buf, w, h, 0.6, 0.8, true, &mut lut);
        assert_eq!(lut.packed.capacity(), cap);
    }
}
