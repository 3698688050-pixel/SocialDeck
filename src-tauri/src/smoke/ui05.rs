//! Round 05: exercise local snippets through the real React UI and Tauri bridge.
use super::ui03::*;
use super::*;
use std::time::Duration;
use tauri::PhysicalSize;

fn set_textarea(rail: &crate::View, selector: &str, value: &str) {
    let code = format!(
        "(() => {{ const el = document.querySelector({}); if (!el || el.disabled) return false; const setter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set; setter.call(el, {}); el.dispatchEvent(new Event('input', {{ bubbles: true }})); return true; }})()",
        string(selector),
        string(value)
    );
    assert_eq!(
        perf::query(rail, &code),
        "true",
        "could not fill {selector}"
    );
}

fn wait_item(rail: &crate::View, title: &str, content: Option<&str>) {
    let expected = match content {
        Some(content) => format!(
            "li.querySelector('.snippet-content')?.textContent === {}",
            string(content)
        ),
        None => "true".into(),
    };
    let expression = format!(
        "Array.from(document.querySelectorAll('.snippet-item')).some(li => li.querySelector('.snippet-title')?.textContent === {} && {expected})",
        string(title)
    );
    wait_until(rail, 15, &format!("snippet item {title}"), &expression);
}

fn wait_item_absent(rail: &crate::View, title: &str) {
    let expression = format!(
        "!Array.from(document.querySelectorAll('.snippet-item')).some(li => li.querySelector('.snippet-title')?.textContent === {})",
        string(title)
    );
    wait_until(rail, 12, &format!("snippet {title} absent"), &expression);
}

fn item_action(title: &str, action: &str) -> String {
    format!(
        "Array.from(document.querySelectorAll('.snippet-item')).find(li => li.querySelector('.snippet-title')?.textContent === {})?.querySelector('[data-snippets=\"{action}\"]')",
        string(title)
    )
}

fn create_snippet(rail: &crate::View, title: &str, content: &str) {
    click_selector(rail, "new snippet", "[data-snippets='new']");
    wait_text(rail, 10, "#snippet-dialog-title", "新增话术");
    set_input(rail, "#snippet-title", title);
    set_textarea(rail, "#snippet-content", content);
    click_selector(
        rail,
        "create snippet",
        ".snippet-dialog button[type='submit']",
    );
    wait_gone(rail, 15, ".dialog-backdrop", "snippet editor closed");
    wait_item(rail, title, Some(content));
}

fn open_snippets(rail: &crate::View) {
    click_selector(rail, "open snippets", "button.snippets-button");
    wait_text(rail, 15, "#snippets-title", "常用话术");
    wait_until(
        rail,
        15,
        "snippets loaded",
        "document.querySelector('[data-snippets=\"new\"]') && !document.querySelector('[data-snippets=\"new\"]').disabled",
    );
}

fn close_snippets(rail: &crate::View, c: &Control) {
    click_selector(rail, "close snippets", "button.settings-back");
    wait_gone(rail, 15, "#snippets-title", "snippets closed");
    wait(c, 15, |r| r.panel == Panel::Rail);
}

fn create_workspace(rail: &crate::View, c: &Control, name: &str) {
    click_selector(rail, "open workspaces", "button.workspace-button");
    workspaces_ready(rail, "工作空间");
    click_selector(rail, "new workspace", ".workspace-new-button");
    wait_text(rail, 10, "#workspace-dialog-title", "新建工作空间");
    set_input(rail, "#workspace-name", name);
    click_selector(
        rail,
        "create workspace",
        ".workspace-dialog button[type='submit']",
    );
    wait_text(
        rail,
        10,
        "#workspace-dialog-title",
        &format!("切换到「{name}」？"),
    );
    click_selector(
        rail,
        "confirm workspace",
        ".workspace-dialog button[type='submit']",
    );
    wait_gone(rail, 15, ".dialog-backdrop", "workspace dialog closed");
    wait_text(rail, 15, ".workspace-current-name", name);
    click_selector(rail, "close workspaces", "button.settings-back");
    wait_gone(rail, 15, "#workspace-title", "workspace manager closed");
    wait(c, 15, |r| r.panel == Panel::Rail);
}

fn switch_workspace(rail: &crate::View, c: &Control, name: &str) {
    click_selector(rail, "open workspaces", "button.workspace-button");
    workspaces_ready(rail, "工作空间");
    click_label(rail, &format!("切换到「{name}」"));
    wait_text(
        rail,
        10,
        "#workspace-dialog-title",
        &format!("切换到「{name}」？"),
    );
    click_selector(
        rail,
        "confirm workspace",
        ".workspace-dialog button[type='submit']",
    );
    wait_gone(rail, 15, ".dialog-backdrop", "workspace dialog closed");
    wait_text(rail, 15, ".workspace-current-name", name);
    click_selector(rail, "close workspaces", "button.settings-back");
    wait_gone(rail, 15, "#workspace-title", "workspace manager closed");
    wait(c, 15, |r| r.panel == Panel::Rail);
}

fn wait_badge(rail: &crate::View, name: &str) {
    let expression = format!(
        "document.querySelector('[data-snippets-workspace]')?.textContent === {}",
        string(name)
    );
    wait_until(rail, 12, &format!("workspace badge {name}"), &expression);
}

fn first_launch(host: &Host, c: &Control, rail: &crate::View) {
    wait(c, 25, |r| {
        r.panel == Panel::Rail
            && r.active == Some(Site::Whatsapp)
            && r.phases[0] == Some(Phase::Ready)
    });
    let personal = "个人报价：100 元\n第二行保留";
    let personal_updated = "个人报价：120 元\n已更新";
    let work_content = "工作报价：200 元";

    open_snippets(rail);
    wait_badge(rail, "个人");
    wait_until(
        rail,
        8,
        "personal snippets start empty",
        "document.querySelector('.snippets-empty')?.textContent.includes('这个空间还没有话术。')",
    );
    create_snippet(rail, "报价回复", personal);
    create_snippet(rail, "临时话术", "临时内容");
    wait_item(rail, "临时话术", Some("临时内容"));

    click(
        rail,
        "delete temporary snippet",
        &item_action("临时话术", "delete"),
    );
    wait_text(rail, 10, "#snippet-delete-title", "删除这条话术？");
    assert_true(
        rail,
        8,
        "delete dialog marks workspace and title",
        "document.querySelector('#snippet-delete-description')?.textContent.includes('临时话术') && document.querySelector('#snippet-delete-description')?.textContent.includes('个人')",
    );
    click_selector(
        rail,
        "cancel delete",
        ".snippet-delete-dialog .dialog-button.secondary",
    );
    wait_gone(rail, 12, ".dialog-backdrop", "delete dialog cancelled");
    wait_item(rail, "临时话术", Some("临时内容"));

    click(
        rail,
        "delete temporary snippet again",
        &item_action("临时话术", "delete"),
    );
    wait_text(rail, 10, "#snippet-delete-title", "删除这条话术？");
    click_selector(
        rail,
        "confirm delete",
        ".snippet-delete-dialog button[type='submit']",
    );
    wait_gone(rail, 12, ".dialog-backdrop", "delete confirmed");
    wait_item_absent(rail, "临时话术");
    assert_true(rail, 8, "deleted notice", "document.querySelector('.snippets-feedback')?.textContent.includes('已删除「临时话术」。')");

    set_input(rail, "[data-snippets='search']", "120");
    wait_until(
        rail,
        8,
        "search narrows results",
        "document.querySelectorAll('.snippet-item').length === 0 && document.querySelector('.snippets-empty')?.textContent.includes('没有匹配的话术。')",
    );
    click_selector(rail, "clear search", "[data-snippets='clear']");
    wait_item(rail, "报价回复", Some(personal));

    click(
        rail,
        "copy personal snippet",
        &item_action("报价回复", "copy"),
    );
    let start = Instant::now();
    while crate::snippets::last_copied_for_smoke().as_deref() != Some(personal) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "copy command did not write the exact snippet"
        );
        thread::sleep(Duration::from_millis(70));
    }
    assert_true(
        rail,
        8,
        "copy feedback appears",
        "document.querySelector('.snippets-feedback')?.textContent.includes('已复制「报价回复」。请自行粘贴到对话中。') && document.querySelector('[data-snippet-id] [data-snippets=\"copy\"]')?.textContent.includes('已复制')",
    );
    let scale = host.scale_factor().unwrap();
    host.set_size(PhysicalSize::new(
        (960.0 * scale).round() as u32,
        (640.0 * scale).round() as u32,
    ))
    .unwrap();
    wait_until(
        rail,
        8,
        "snippets panel at minimum window",
        "innerWidth >= 900 && innerWidth <= 965 && innerHeight >= 600 && innerHeight <= 645",
    );
    thread::sleep(Duration::from_millis(250));
    let bounds = perf::query(
        rail,
        "(() => { const main = document.querySelector('main'); const item = document.querySelector('.snippet-content'); return [main.scrollWidth, main.clientWidth, item.scrollWidth, item.clientWidth].join('|'); })()",
    );
    let bounds = bounds
        .trim_matches('"')
        .split('|')
        .map(|n| n.parse::<u32>().unwrap())
        .collect::<Vec<_>>();
    assert!(
        bounds[0] <= bounds[1] + 1,
        "snippets main overflow {bounds:?}"
    );
    assert!(
        bounds[2] <= bounds[3] + 1,
        "snippet content overflow {bounds:?}"
    );
    println!("PASS snippets narrow 960x640 layout: main/text {bounds:?}");

    click(
        rail,
        "edit personal snippet",
        &item_action("报价回复", "edit"),
    );
    wait_text(rail, 10, "#snippet-dialog-title", "编辑话术");
    assert_true(
        rail,
        8,
        "edit dialog has original content",
        &format!(
            "document.querySelector('#snippet-content')?.value === {}",
            string(personal)
        ),
    );
    set_textarea(rail, "#snippet-content", personal_updated);
    click_selector(
        rail,
        "save personal snippet",
        ".snippet-dialog button[type='submit']",
    );
    wait_gone(rail, 12, ".dialog-backdrop", "edit dialog closed");
    wait_item(rail, "报价回复", Some(personal_updated));
    assert_true(rail, 8, "updated notice", "document.querySelector('.snippets-feedback')?.textContent.includes('已保存「报价回复」。')");
    close_snippets(rail, c);

    create_workspace(rail, c, "工作");
    open_snippets(rail);
    wait_badge(rail, "工作");
    wait_until(
        rail,
        8,
        "work snippets start empty and do not show personal content",
        "document.querySelectorAll('.snippet-item').length === 0 && !document.body.textContent.includes('个人报价：120 元')",
    );
    create_snippet(rail, "报价回复", work_content);
    assert_true(
        rail,
        8,
        "work keeps its own copy of same title",
        "document.querySelector('.snippets-feedback')?.textContent.includes('已新增「报价回复」。')",
    );
    close_snippets(rail, c);

    switch_workspace(rail, c, "个人");
    open_snippets(rail);
    wait_badge(rail, "个人");
    wait_item(rail, "报价回复", Some(personal_updated));
    assert_true(
        rail,
        8,
        "personal workspace does not show work content",
        "!document.body.textContent.includes('工作报价：200 元')",
    );
    close_snippets(rail, c);
    println!("PASS snippets UI: create, edit, search, cancel/confirm delete, copy feedback, same-title workspace isolation");
}

fn restart(_host: &Host, c: &Control, rail: &crate::View) {
    let personal_updated = "个人报价：120 元\n已更新";
    let work_content = "工作报价：200 元";
    wait(c, 25, |r| {
        r.panel == Panel::Rail
            && r.active == Some(Site::Whatsapp)
            && r.phases[0] == Some(Phase::Ready)
    });
    open_snippets(rail);
    wait_badge(rail, "个人");
    wait_item(rail, "报价回复", Some(personal_updated));
    assert_true(
        rail,
        8,
        "restart does not show work content in personal",
        "!document.body.textContent.includes('工作报价：200 元')",
    );
    close_snippets(rail, c);
    switch_workspace(rail, c, "工作");
    open_snippets(rail);
    wait_badge(rail, "工作");
    wait_item(rail, "报价回复", Some(work_content));
    assert_true(
        rail,
        8,
        "restart keeps work content separate",
        "!document.body.textContent.includes('个人报价：120 元')",
    );
    println!("PASS restart restores both workspaces' same-title snippets independently");
}

pub(super) fn exercise(host: &Host, c: &Control) {
    let rail = host.get_webview("shell").expect("shell webview");
    if std::env::args().any(|a| a == "ui05-restart") {
        restart(host, c, &rail);
    } else {
        first_launch(host, c, &rail);
    }
}
