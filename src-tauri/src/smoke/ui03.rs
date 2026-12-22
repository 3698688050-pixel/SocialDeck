//! Round 03: drive the actual React shell through the real Tauri bridge.
//! The only remote documents are the loopback language fixtures in tests/fixture.
use super::*;
use std::{fs, time::Duration};
use tauri::PhysicalSize;

pub(super) fn string(value: &str) -> String {
    serde_json::to_string(value).unwrap()
}

pub(super) fn wait_until(rail: &crate::View, seconds: u64, label: &str, expression: &str) {
    let start = Instant::now();
    loop {
        let script = format!("Boolean({expression})");
        if perf::query(rail, &script) == "true" {
            return;
        }
        if start.elapsed() >= Duration::from_secs(seconds) {
            let body = perf::query(
                rail,
                "document.body ? document.body.textContent.slice(0, 4500) : ''",
            );
            let error = perf::query(rail, "window.__socialDeckProbe || ''");
            panic!("UI smoke timeout: {label}\nprobe={error}\nscreen={body}");
        }
        thread::sleep(Duration::from_millis(90));
    }
}

pub(super) fn click(rail: &crate::View, label: &str, element: &str) {
    let start = Instant::now();
    loop {
        let code = format!(
            "(() => {{ try {{ const el = {element}; if (!el || el.disabled) return false; el.click(); return true; }} catch (e) {{ window.__socialDeckProbe = String(e); return false; }} }})()"
        );
        if perf::query(rail, &code) == "true" {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(6),
            "could not click {label}; screen={}",
            perf::query(
                rail,
                "document.body ? document.body.textContent.slice(0, 2500) : ''"
            )
        );
        thread::sleep(Duration::from_millis(70));
    }
}

pub(super) fn click_selector(rail: &crate::View, label: &str, selector: &str) {
    click(
        rail,
        label,
        &format!("document.querySelector({})", string(selector)),
    );
}

pub(super) fn click_label(rail: &crate::View, label: &str) {
    let element = format!(
        "Array.from(document.querySelectorAll('button')).find(b => b.getAttribute('aria-label') === {})",
        string(label)
    );
    click(rail, label, &element);
}

pub(super) fn wait_text(rail: &crate::View, seconds: u64, selector: &str, expected: &str) {
    let expression = format!(
        "document.querySelector({})?.textContent?.trim() === {}",
        string(selector),
        string(expected)
    );
    wait_until(
        rail,
        seconds,
        &format!("{selector} = {expected}"),
        &expression,
    );
}

pub(super) fn wait_gone(rail: &crate::View, seconds: u64, selector: &str, label: &str) {
    let expression = format!("!document.querySelector({})", string(selector));
    wait_until(rail, seconds, label, &expression);
}

pub(super) fn set_input(rail: &crate::View, selector: &str, value: &str) {
    let code = format!(
        "(() => {{ const el = document.querySelector({}); if (!el || el.disabled) return false; const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set; setter.call(el, {}); el.dispatchEvent(new Event('input', {{ bubbles: true }})); return true; }})()",
        string(selector),
        string(value)
    );
    assert_eq!(
        perf::query(rail, &code),
        "true",
        "could not fill {selector}"
    );
}

pub(super) fn set_select(rail: &crate::View, label: &str, value: &str) {
    let code = format!(
        "(() => {{ const el = Array.from(document.querySelectorAll('select')).find(e => e.getAttribute('aria-label') === {}); if (!el || el.disabled) return false; const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set; setter.call(el, {}); el.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }})()",
        string(label),
        string(value)
    );
    assert_eq!(
        perf::query(rail, &code),
        "true",
        "could not change select {label}"
    );
}

pub(super) fn settings_ready(rail: &crate::View, title: &str) {
    wait_text(rail, 15, "#settings-title", title);
    let expression = "document.querySelector('input[name=\"ui-language\"]') && !document.querySelector('input[name=\"ui-language\"]').disabled";
    wait_until(rail, 15, "settings controls enabled", expression);
}

pub(super) fn workspaces_ready(rail: &crate::View, title: &str) {
    wait_text(rail, 15, "#workspace-title", title);
    wait_until(
        rail,
        15,
        "workspace manager enabled",
        "document.querySelector('.workspace-new-button') && !document.querySelector('.workspace-new-button').disabled",
    );
}

pub(super) fn dialog_title(rail: &crate::View, selector: &str, expected: &str) {
    wait_text(rail, 10, selector, expected);
}

pub(super) fn dialog_closed(rail: &crate::View) {
    wait_gone(rail, 15, ".dialog-backdrop", "dialog closed");
}

pub(super) fn assert_true(rail: &crate::View, seconds: u64, label: &str, expression: &str) {
    wait_until(rail, seconds, label, expression);
}

fn read_json(root: &std::path::Path, name: &str) -> serde_json::Value {
    serde_json::from_slice(&fs::read(root.join(name)).unwrap_or_else(|_| panic!("missing {name}")))
        .unwrap()
}

pub(super) fn await_title(view: &crate::View, expected: &str) {
    let expected_json = string(expected);
    let start = Instant::now();
    loop {
        let title = perf::query(view, "document.title");
        if title == expected_json {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "expected site title {expected}, got {title}"
        );
        thread::sleep(Duration::from_millis(80));
    }
}

fn active_page(host: &Host, c: &Control, site: Site, language: &str, seconds: u64) -> crate::View {
    let report = wait(c, seconds, |r| {
        r.panel == Panel::Rail
            && r.active == Some(site)
            && r.phases[site as usize] == Some(Phase::Ready)
    });
    let id = report.ids[site as usize].expect("active instance id");
    let view = host
        .get_webview(&format!("{}-{}", site.label(), id))
        .expect("local fixture webview");
    await_title(&view, language);
    view
}

fn measure_narrow(rail: &crate::View, host: &Host, selector: &str, label: &str) {
    let scale = host.scale_factor().unwrap();
    host.set_size(PhysicalSize::new(
        (960.0 * scale).round() as u32,
        (640.0 * scale).round() as u32,
    ))
    .unwrap();
    assert_true(
        rail,
        8,
        "minimum window applies",
        "innerWidth >= 900 && innerWidth <= 965 && innerHeight >= 600 && innerHeight <= 645",
    );
    thread::sleep(Duration::from_millis(350));
    let code = format!(
        "JSON.stringify((() => {{ const main = document.querySelector('main'); const el = document.querySelector({}); const m = main.getBoundingClientRect(); const r = el.getBoundingClientRect(); return {{ vw: innerWidth, vh: innerHeight, mainWidth: main.clientWidth, mainScrollWidth: main.scrollWidth, mainHeight: main.clientHeight, mainScrollHeight: main.scrollHeight, textRight: Math.round(r.right), mainRight: Math.round(m.right), textWidth: Math.round(r.width) }}; }})())",
        string(selector)
    );
    let encoded = perf::query(rail, &code);
    let encoded: serde_json::Value = serde_json::from_str(&encoded).unwrap();
    let report: serde_json::Value =
        serde_json::from_str(encoded.as_str().expect("measurement JSON string")).unwrap();
    let main_width = report["mainWidth"].as_u64().unwrap();
    let scroll_width = report["mainScrollWidth"].as_u64().unwrap();
    let text_right = report["textRight"].as_i64().unwrap();
    let main_right = report["mainRight"].as_i64().unwrap();
    assert!(
        scroll_width <= main_width + 1,
        "{label}: horizontal overflow {scroll_width} > {main_width}: {report}"
    );
    assert!(
        text_right <= main_right + 1,
        "{label}: long copy escaped its container {text_right} > {main_right}: {report}"
    );
    assert!(report["mainHeight"].as_u64().unwrap() > 0);
    println!("PASS narrow {label}: {report}");
}

fn open_language(rail: &crate::View, expected_title: &str) {
    settings_ready(rail, expected_title);
}

fn first_launch(host: &Host, c: &Control, rail: &crate::View) {
    let root = profile_root().unwrap();
    let initial = wait(c, 25, |r| {
        r.panel == Panel::Rail
            && r.active == Some(Site::Whatsapp)
            && r.phases[0] == Some(Phase::Ready)
    });
    assert!(initial.valid, "initial hidden layout mismatch: {initial:?}");
    assert_true(
        rail,
        15,
        "rail shows default workspace",
        "document.querySelector('button.workspace-button')?.getAttribute('aria-label') === '当前空间：个人。打开空间管理' && !document.querySelector('button.workspace-button').disabled",
    );
    click_selector(rail, "initial X", "button.site-button.x");
    let _ = active_page(host, c, Site::X, "zh-CN", 25);
    println!("PASS real rail shows workspace and opens local X page (zh-CN request)");

    click_selector(rail, "workspace manager", "button.workspace-button");
    workspaces_ready(rail, "工作空间");
    assert_true(
        rail,
        10,
        "default archive is disabled",
        "document.querySelector('main').textContent.includes('默认空间不可归档')",
    );

    let long_name: String = "协作工作空间".repeat(11).chars().take(64).collect();
    click_selector(rail, "new workspace", ".workspace-new-button");
    dialog_title(rail, "#workspace-dialog-title", "新建工作空间");
    set_input(rail, "#workspace-name", &long_name);
    assert_true(
        rail,
        5,
        "64-character workspace name accepted by input",
        &format!(
            "document.querySelector('#workspace-name').value === {}",
            string(&long_name)
        ),
    );
    click_selector(rail, "create", ".workspace-dialog button[type='submit']");
    dialog_title(
        rail,
        "#workspace-dialog-title",
        &format!("切换到「{long_name}」？"),
    );
    click_selector(
        rail,
        "confirm created workspace switch",
        ".workspace-dialog button[type='submit']",
    );
    dialog_closed(rail);
    wait_text(rail, 15, ".workspace-current-name", &long_name);
    assert_true(
        rail,
        8,
        "workspace name updated after native switch",
        &format!("document.querySelector('button.workspace-button').getAttribute('aria-label').startsWith({})", string(&format!("当前空间：{long_name}。"))),
    );
    measure_narrow(
        rail,
        host,
        ".workspace-current-name",
        "workspace manager with 64-character name",
    );

    click_label(rail, &format!("重命名「{long_name}」"));
    dialog_title(rail, "#workspace-dialog-title", "重命名空间");
    assert_true(
        rail,
        5,
        "rename dialog contains original name",
        &format!(
            "document.querySelector('#workspace-name').value === {}",
            string(&long_name)
        ),
    );
    set_input(rail, "#workspace-name", "工作 · 客服");
    click_selector(
        rail,
        "save workspace name",
        ".workspace-dialog button[type='submit']",
    );
    dialog_closed(rail);
    wait_text(rail, 15, ".workspace-current-name", "工作 · 客服");
    wait_until(
        rail,
        10,
        "renamed workspace in rail",
        "document.querySelector('button.workspace-button').getAttribute('aria-label') === '当前空间：工作 · 客服。打开空间管理'",
    );
    println!("PASS create, 64-character narrow layout, native switch and rename through React");

    click_label(rail, "切换到「个人」");
    dialog_title(rail, "#workspace-dialog-title", "切换到「个人」？");
    click_selector(
        rail,
        "confirm switch back",
        ".workspace-dialog button[type='submit']",
    );
    dialog_closed(rail);
    wait_text(rail, 15, ".workspace-current-name", "个人");
    click_label(rail, "归档「工作 · 客服」");
    wait_until(
        rail,
        12,
        "archive moves to archived list",
        "Array.from(document.querySelectorAll('button')).some(b => b.getAttribute('aria-label') === '恢复「工作 · 客服」' && !b.disabled)",
    );
    let archived = read_json(&root, "workspaces.json");
    assert!(archived["spaces"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["name"] == "工作 · 客服" && s["archived"] == true));
    click_label(rail, "恢复「工作 · 客服」");
    wait_until(
        rail,
        12,
        "restore returns to other list",
        "Array.from(document.querySelectorAll('button')).some(b => b.getAttribute('aria-label') === '切换到「工作 · 客服」' && !b.disabled)",
    );
    let restored = read_json(&root, "workspaces.json");
    assert!(restored["spaces"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["name"] == "工作 · 客服" && s["archived"] == false));
    println!(
        "PASS native archive and restore preserve the renamed workspace through React controls"
    );
    click_selector(rail, "close workspace manager", "button.settings-back");
    wait_gone(rail, 15, "#workspace-title", "workspace manager closed");
    wait(c, 15, |r| r.panel == Panel::Rail);
    let x_view = active_page(host, c, Site::X, "zh-CN", 25);
    println!("PASS return to active platform shows local X page in original workspace");

    click_selector(rail, "open settings", "button.settings-button");
    open_language(rail, "设置");
    measure_narrow(rail, host, ".language-card", "settings language card");
    click_selector(
        rail,
        "interface language English",
        "input[name='ui-language'][value='en']",
    );
    dialog_title(rail, "#language-dialog-title", "Interface language updated");
    assert_true(
        rail,
        8,
        "English shell updated immediately",
        "document.documentElement.lang === 'en-US' && document.querySelector('button.settings-button').textContent.trim() === 'Settings' && document.querySelector('#settings-title').textContent === 'Settings'",
    );
    let prefs = read_json(&root, "settings.json");
    assert_eq!(prefs["languages"]["ui"], "en");
    assert_eq!(prefs["languages"]["web"], "interface");
    click_selector(
        rail,
        "apply web language next launch",
        ".confirm-dialog .dialog-button.secondary",
    );
    dialog_closed(rail);
    assert_true(
        rail,
        10,
        "deferred preference and pending sites visible",
        "document.querySelector('main').textContent.includes('Applies on next launch: WhatsApp, X, Instagram, Telegram')",
    );
    thread::sleep(Duration::from_millis(550));
    assert_eq!(
        perf::query(&x_view, "document.title"),
        "\"zh-CN\"",
        "next-launch must not reload the current page"
    );
    println!("PASS real UI language immediate update and next-launch request stays deferred");

    click_selector(
        rail,
        "global web language English",
        "input[name='web-language'][value='en']",
    );
    dialog_title(
        rail,
        "#language-dialog-title",
        "Change preferred web language?",
    );
    assert_true(
        rail,
        8,
        "affected sites shown before reload",
        "document.querySelector('.confirm-dialog').textContent.includes('Affected sites') && document.querySelector('.confirm-dialog').textContent.includes('WhatsApp') && document.querySelector('.confirm-dialog').textContent.includes('Telegram')",
    );
    click_selector(
        rail,
        "reload web language now",
        ".confirm-dialog .dialog-button.primary",
    );
    dialog_closed(rail);
    await_title(&x_view, "en-US");
    assert_eq!(read_json(&root, "settings.json")["languages"]["web"], "en");
    assert_true(
        rail,
        10,
        "reload success notice",
        "document.querySelector('main').textContent.includes('Preferences saved and affected sites reloaded.')",
    );
    println!("PASS real WebView reload changes server-observed request to en-US");

    set_select(rail, "Preferred web language for X", "zhHant");
    dialog_title(
        rail,
        "#language-dialog-title",
        "Change preferred web language?",
    );
    assert_true(
        rail,
        8,
        "single site exception only affects X",
        "document.querySelector('.confirm-dialog').textContent.includes('X') && !document.querySelector('.confirm-dialog').textContent.includes('WhatsApp')",
    );
    click_selector(
        rail,
        "reload single-site exception",
        ".confirm-dialog .dialog-button.primary",
    );
    dialog_closed(rail);
    await_title(&x_view, "zh-TW");
    let saved = read_json(&root, "workspaces.json");
    let personal = &saved["spaces"][0];
    assert_eq!(personal["overrides"][1], "zhHant");
    println!("PASS single-site exception reload reaches zh-TW only for X in this workspace");

    click_selector(
        rail,
        "workspace manager from settings",
        "button.workspace-button",
    );
    workspaces_ready(rail, "Workspaces");
    click_label(rail, "Switch to “工作 · 客服”");
    dialog_title(rail, "#workspace-dialog-title", "Switch to “工作 · 客服”?");
    click_selector(
        rail,
        "switch to work",
        ".workspace-dialog button[type='submit']",
    );
    dialog_closed(rail);
    wait_text(rail, 15, ".workspace-current-name", "工作 · 客服");
    click_selector(
        rail,
        "settings for work workspace",
        "button.settings-button",
    );
    open_language(rail, "Settings");
    wait_until(
        rail,
        10,
        "work X inherits global web language",
        "Array.from(document.querySelectorAll('select')).find(s => s.getAttribute('aria-label') === 'Preferred web language for X')?.value === ''",
    );
    assert_true(
        rail,
        8,
        "work still inherits the global preference rather than personal override",
        "document.querySelector('main').textContent.includes('Only affects the selected platform in “工作 · 客服”')",
    );
    println!("PASS another workspace shows inherited global web preference, not personal override");

    click_selector(rail, "workspaces back", "button.workspace-button");
    workspaces_ready(rail, "Workspaces");
    click_label(rail, "Switch to “个人”");
    dialog_title(rail, "#workspace-dialog-title", "Switch to “个人”?");
    click_selector(
        rail,
        "switch back to personal",
        ".workspace-dialog button[type='submit']",
    );
    dialog_closed(rail);
    wait_text(rail, 15, ".workspace-current-name", "个人");
    click_selector(rail, "close workspaces", "button.settings-back");
    wait_gone(rail, 15, "#workspace-title", "workspace manager closed");
    wait(c, 15, |r| r.panel == Panel::Rail);
    let _ = active_page(host, c, Site::X, "zh-TW", 25);
    println!("PASS final state: natural English interface, zh-TW on personal X, original workspace restored");
}

fn restart(host: &Host, c: &Control, rail: &crate::View) {
    let _ = active_page(host, c, Site::X, "zh-TW", 30);
    assert_true(
        rail,
        15,
        "persisted English UI and active workspace restored",
        "document.documentElement.lang === 'en-US' && document.querySelector('button.settings-button').textContent.trim() === 'Settings' && document.querySelector('button.workspace-button').getAttribute('aria-label') === 'Current workspace: 个人. Open workspace manager'",
    );
    click_selector(
        rail,
        "reopen settings after restart",
        "button.settings-button",
    );
    settings_ready(rail, "Settings");
    assert_true(
        rail,
        10,
        "language selections persisted across real process restart",
        "document.querySelector('input[name=\"ui-language\"][value=\"en\"]').checked && document.querySelector('input[name=\"web-language\"][value=\"en\"]').checked && Array.from(document.querySelectorAll('select')).find(s => s.getAttribute('aria-label') === 'Preferred web language for X')?.value === 'zhHant'",
    );
    assert_true(
        rail,
        8,
        "persisted per-space exception has no pending reload",
        "!document.querySelector('main').textContent.includes('Applies on next launch')",
    );
    println!("PASS real process restart keeps English UI, English global web preference and personal X zh-TW exception");

    click_selector(
        rail,
        "open workspaces after restart",
        "button.workspace-button",
    );
    workspaces_ready(rail, "Workspaces");
    click_label(rail, "Switch to “工作 · 客服”");
    dialog_title(rail, "#workspace-dialog-title", "Switch to “工作 · 客服”?");
    click_selector(
        rail,
        "switch to work after restart",
        ".workspace-dialog button[type='submit']",
    );
    dialog_closed(rail);
    wait_text(rail, 15, ".workspace-current-name", "工作 · 客服");
    click_selector(
        rail,
        "close workspaces after restart",
        "button.settings-back",
    );
    wait_gone(rail, 15, "#workspace-title", "workspace manager closed");
    wait(c, 15, |r| r.panel == Panel::Rail);
    click_selector(rail, "load work X", "button.site-button.x");
    let _ = active_page(host, c, Site::X, "en-US", 25);
    println!("PASS real restart isolates personal zh-TW override from work inheriting en-US");
}

fn verify_window_icons(host: &Host) {
    use windows_sys::Win32::UI::Shell::GetCurrentProcessExplicitAppUserModelID;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, LoadIconW, SendMessageW, GWLP_HINSTANCE, ICON_BIG, ICON_SMALL,
        WM_GETICON,
    };
    let mut id = std::ptr::null_mut();
    // SAFETY: the shell allocates the returned UTF-16 string with CoTaskMemAlloc.
    let hr = unsafe { GetCurrentProcessExplicitAppUserModelID(&mut id) };
    assert!(hr >= 0 && !id.is_null(), "missing Windows application ID");
    let actual = webview2_com::take_pwstr(windows_core::PWSTR(id));
    assert_eq!(actual, host.app_handle().config().identifier);
    println!("PASS Windows app identity matches the shortcut ID {actual}");
    let hwnd = host.hwnd().unwrap().0;
    // SAFETY: the hidden test host is alive. LoadIconW returns a shared resource handle.
    unsafe {
        let module = GetWindowLongPtrW(hwnd, GWLP_HINSTANCE) as *mut std::ffi::c_void;
        assert!(!module.is_null());
        let id = tauri::utils::platform::WINDOWS_APP_ICON_RESOURCE_ID;
        let expected = LoadIconW(module, id as *const u16);
        assert!(!expected.is_null(), "missing executable icon");
        let small = SendMessageW(hwnd, WM_GETICON, ICON_SMALL as usize, 0);
        let big = SendMessageW(hwnd, WM_GETICON, ICON_BIG as usize, 0);
        assert_ne!(small, 0, "missing title bar icon");
        assert_eq!(
            big, expected as isize,
            "taskbar must use the executable icon"
        );
    }
    println!("PASS title bar icon set and taskbar icon matches the executable");
}

pub(super) fn exercise(host: &Host, c: &Control) {
    verify_window_icons(host);
    let rail = host.get_webview("shell").expect("shell webview");
    if std::env::args().any(|a| a == "ui03-restart") {
        restart(host, c, &rail);
    } else {
        first_launch(host, c, &rail);
    }
}
