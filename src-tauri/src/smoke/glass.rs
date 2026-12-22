//! Local fixture only. No screenshots. The flash probe reduces one point on a
//! known solid test page to luminance, without saving image data.
use super::*;
use crate::{deck::Frame, transition, transition::Mode};
use windows_sys::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::{ClientToScreen, GetDC, GetPixel, ReleaseDC},
    UI::{Input::KeyboardAndMouse::GetFocus, WindowsAndMessaging::*},
};

fn ui<T: Send + 'static>(host: &Host, job: impl FnOnce(&Host) -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    let owner = host.clone();
    host.run_on_main_thread(move || {
        let _ = tx.send(job(&owner));
    })
    .unwrap();
    rx.recv_timeout(Duration::from_secs(5))
        .expect("glass UI timeout")
}

fn sample(host: &Host, f: Frame) -> Option<(u8, bool, bool, bool)> {
    ui(host, move |host| {
        let layer = transition::active_window()?;
        let owner = host.hwnd().ok()?.0;
        let mut point = POINT {
            x: f.x as i32,
            y: f.y as i32,
        };
        let mut rect = RECT::default();
        let mut alpha = 0;
        // SAFETY: called synchronously on the owning UI thread, querying only our popup.
        unsafe {
            ClientToScreen(owner, &mut point);
            GetWindowRect(layer, &mut rect);
            GetLayeredWindowAttributes(
                layer,
                std::ptr::null_mut(),
                &mut alpha,
                std::ptr::null_mut(),
            );
            let aligned = (rect.left, rect.top, rect.right, rect.bottom)
                == (
                    point.x,
                    point.y,
                    point.x + f.width as i32,
                    point.y + f.height as i32,
                );
            point.x += (f.width / 2) as i32;
            point.y += (f.height / 2) as i32;
            let hit = WindowFromPoint(point);
            let mut above = GetWindow(owner, GW_HWNDPREV);
            while !above.is_null() && above != layer {
                above = GetWindow(above, GW_HWNDPREV);
            }
            let owned = above == layer
                && IsWindowVisible(layer) != 0
                && GetWindow(layer, GW_OWNER) == owner;
            let pass =
                IsChild(owner, hit) != 0 && GetFocus() != layer && GetForegroundWindow() != layer;
            Some((alpha, aligned, owned, pass))
        }
    })
}

fn frame(host: &Host, deck: crate::deck::Deck, scale: f64) -> Frame {
    Layout::new(host.inner_size().unwrap(), scale)
        .unwrap()
        .frame(deck, deck.focused())
        .unwrap()
}

fn verify_fade(host: &Host, deck: crate::deck::Deck) {
    let rect = frame(host, deck, host.scale_factor().unwrap());
    let started = Instant::now();
    let mut values = Vec::new();
    while let Some((alpha, aligned, owned, pass)) = sample(host, rect) {
        assert!(
            aligned && owned && pass,
            "geometry={aligned} owned={owned} hit_through={pass}"
        );
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "stuck overlay"
        );
        if values.last() != Some(&alpha) {
            values.push(alpha);
        }
        thread::sleep(Duration::from_millis(8));
    }
    println!(
        "glass alpha={values:?} remaining_ms={}",
        started.elapsed().as_millis()
    );
    assert!(values.len() >= 3 && values.windows(2).all(|w| w[0] > w[1]));
}

// Exercise real popup and child bounds at fractional layout scales. This does
// not change Windows DPI or emulate a monitor crossing.
fn check_scales(host: &Host, r: &Report) {
    let site = r.deck.focused();
    let id = r.ids[site as usize].unwrap();
    let view = host.get_webview(&format!("{}-{id}", site.label())).unwrap();
    for scale in [1., 1.25, 1.5, 1.75, host.scale_factor().unwrap()] {
        let f = frame(host, r.deck, scale);
        view.set_bounds(f.rect()).unwrap();
        assert_eq!(
            view.position().unwrap(),
            tauri::PhysicalPosition::new(f.x as i32, f.y as i32)
        );
        assert_eq!(view.size().unwrap(), PhysicalSize::new(f.width, f.height));
        ui(host, move |host| {
            Mode::NativeOverlay.apply(host, Some(f), true, false, false)
        });
        assert!(
            matches!(sample(host, f), Some((1.., true, true, true))),
            "scale {scale}"
        );
    }
    ui(host, |_| transition::cancel());
    println!("PASS WebView2/popup physical bounds at simulated layout scales 100/125/150/175% and host DPI");
}

fn check_rail(rail: &crate::View) {
    let expected = serde_json::to_string(&Mode::current()).unwrap();
    ui03::wait_until(
        rail,
        5,
        "capsule and selected button aligned",
        &format!(
            r#"(() => {{
        const capsule = document.querySelector('.rail-capsule');
        const button = document.querySelector('.site-button[aria-pressed=true]');
        if (!capsule || !button || document.querySelector('.app-frame').dataset.glass !== {expected}) return false;
        const a = capsule.getBoundingClientRect(), b = button.getBoundingClientRect();
        return Math.abs(a.top - b.top) < 1 && a.height === b.height && a.width === b.width
            && getComputedStyle(capsule).pointerEvents === 'none';
    }})()"#
        ),
    );
}

fn select(c: &Control, site: Site) -> Report {
    c.choose(site, false).unwrap();
    wait(c, 10, |r| {
        r.active == Some(site) && r.phases[site as usize] == Some(Phase::Ready)
    })
}

fn check_flash(host: &Host, c: &Control, r: &Report) {
    for site in [Site::Whatsapp, Site::X] {
        let id = r.ids[site as usize].unwrap();
        let view = host.get_webview(&format!("{}-{id}", site.label())).unwrap();
        assert_eq!(view.url().unwrap(), local_url(site).unwrap());
    }
    let f = frame(host, r.deck, host.scale_factor().unwrap());
    let brightness = || {
        ui(host, move |host| {
            let owner = host.hwnd().unwrap().0;
            let x = (f.x + f.width / 2) as i32;
            let y = (f.y + f.height / 2) as i32;
            let mut point = POINT { x, y };
            // Only the isolated foreground fixture's client area is eligible.
            unsafe {
                if ClientToScreen(owner, &mut point) == 0
                    || IsChild(owner, WindowFromPoint(point)) == 0
                {
                    return None;
                }
                // The host DC excludes WebView2 children and layered windows. Check the
                // single hit-tested point after desktop composition instead.
                let dc = GetDC(std::ptr::null_mut());
                if dc.is_null() {
                    return None;
                }
                let color = GetPixel(dc, point.x, point.y);
                ReleaseDC(std::ptr::null_mut(), dc);
                (color != u32::MAX)
                    .then_some(((color & 255) + ((color >> 8) & 255) + ((color >> 16) & 255)) / 3)
            }
        })
    };
    for site in [Site::X, Site::Whatsapp] {
        select(c, site);
        thread::sleep(Duration::from_millis(250));
        assert!(
            matches!(brightness(), Some(120..=136)),
            "{site:?} calibration failed"
        );
    }
    let base = brightness().expect("fixture center not visible");
    let mut samples = 0;
    let mut extremes = 0;
    let mut tinted = 0;
    let light = Preferences::load(&profile_root().unwrap()).theme == Theme::Light;
    for site in [Site::X, Site::Whatsapp] {
        c.choose(site, false).unwrap();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(210) {
            if let Some(level) = brightness() {
                samples += 1;
                extremes += usize::from(!(24..=231).contains(&level));
                let delta = level as i32 - base as i32;
                tinted += usize::from(if light { delta > 3 } else { delta < -3 });
            }
            thread::sleep(Duration::from_millis(5));
        }
        wait(c, 5, |r| r.active == Some(site));
    }
    println!(
        "glass synthetic center samples={samples} near_black_or_white={extremes} tinted={tinted}"
    );
    assert!(samples >= 10 && extremes == 0);
    if Mode::current() == Mode::NativeOverlay {
        assert!(tinted > 0, "tint missing from composited fixture");
    }
}

pub(super) fn exercise(host: &Host, c: &Control) {
    let rail = host.get_webview("shell").unwrap();
    wait(c, 15, |r| {
        r.active == Some(Site::Whatsapp) && r.phases[0] == Some(Phase::Ready)
    });
    println!("glass host scale={}", host.scale_factor().unwrap());
    select(c, Site::X);
    let first = select(c, Site::Whatsapp);
    check_flash(host, c, &first);
    if Mode::current() != Mode::NativeOverlay {
        assert!(ui(host, |_| transition::active_window().is_none()));
        check_rail(&rail);
        println!("PASS no native popup in fallback/off mode");
        return;
    }
    select(c, Site::X);
    let latest = select(c, Site::Whatsapp);
    verify_fade(host, latest.deck);
    check_rail(&rail);
    let pos = host.outer_position().unwrap();
    let active = select(c, Site::X);
    host.set_position(tauri::PhysicalPosition::new(pos.x + 12, pos.y + 8))
        .unwrap();
    let scale = host.scale_factor().unwrap();
    assert!(matches!(
        sample(host, frame(host, active.deck, scale)),
        Some((1.., true, true, true))
    ));
    let size = host.inner_size().unwrap();
    host.set_size(PhysicalSize::new(size.width - 80, size.height - 40))
        .unwrap();
    wait(c, 5, |r| r.width == size.width - 80);
    assert!(matches!(
        sample(host, frame(host, active.deck, scale)),
        Some((1.., true, true, true))
    ));
    println!("PASS owner move and resize during fade");
    let moved = select(c, Site::Whatsapp);
    assert_eq!(moved.ids, first.ids);
    verify_fade(host, moved.deck);
    ui04::set_split_select(&rail, "x");
    wait(c, 10, |r| r.deck.split && r.active == Some(Site::Whatsapp));
    select(c, Site::Telegram);
    let split = select(c, Site::Whatsapp);
    assert!(split.deck.split && split.deck.right == Site::X && split.ids[1] == first.ids[1]);
    verify_fade(host, split.deck);
    check_scales(host, &split);
    host.set_size(PhysicalSize::new(
        (960. * scale) as u32,
        (640. * scale) as u32,
    ))
    .unwrap();
    wait(c, 10, |r| r.collapsed);
    let narrow = select(c, Site::X);
    verify_fade(host, narrow.deck);
    check_rail(&rail);
    println!("PASS native overlay, hit testing, latest selection, split and collapsed geometry");
}
