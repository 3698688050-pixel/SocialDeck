use super::queue::{Delivery, Request};

// Only fixed text reaches the Windows notification history. No server text, sender,
// subject, web page title, address, path or command-line activation arguments.
#[cfg(any(test, not(feature = "smoke")))]
fn xml(request: &Request) -> String {
    let source = match request.source.as_str() {
        "whatsapp" => "WhatsApp",
        "x" => "X",
        "instagram" => "Instagram",
        "telegram" => "Telegram",
        _ => "SocialDeck",
    };
    let message = match request.kind.as_str() {
        "newMail" => "收到新邮件 · New mail",
        "webNotification" => "收到网页通知 · Web notification",
        "reauthorizationRequired" => "请重新授权邮箱 · Sign in again",
        "syncFailed" => "邮件同步失败 · Mail sync failed",
        "connectionChanged" => "邮箱连接状态已变化 · Connection changed",
        "test" => "通知测试 · Test notification",
        _ => "有新的提醒 · New notification",
    };
    let audio = if request.silent {
        "<audio silent=\"true\"/>"
    } else {
        ""
    };
    format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{source}</text><text>{message}</text></binding></visual>{audio}</toast>"#
    )
}
#[cfg(not(any(test, feature = "smoke")))]
pub(super) fn show(request: &Request) -> Delivery {
    use windows::{
        Data::Xml::Dom::XmlDocument,
        Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        UI::Notifications::{NotificationSetting, ToastNotification, ToastNotificationManager},
    };
    use windows_core::HSTRING;
    // SAFETY: the manager owns this thread. Balance each successful initialization
    // after all local WinRT objects have been dropped, including on error.
    if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
        return Delivery::Unavailable;
    }
    let result = (|| -> windows_core::Result<Delivery> {
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
            "app.socialdeck.desktop",
        ))?;
        if notifier.Setting()? != NotificationSetting::Enabled {
            return Ok(Delivery::Blocked);
        }
        let document = XmlDocument::new()?;
        document.LoadXml(&HSTRING::from(xml(request)))?;
        let toast = ToastNotification::CreateToastNotification(&document)?;
        let tag: String = request
            .id
            .chars()
            .filter(char::is_ascii_hexdigit)
            .take(16)
            .collect();
        toast.SetTag(&HSTRING::from(tag))?;
        toast.SetGroup(&HSTRING::from("SocialDeck"))?;
        notifier.Show(&toast)?;
        Ok(Delivery::Accepted)
    })();
    unsafe { RoUninitialize() };
    result.unwrap_or(Delivery::Unavailable)
}
#[cfg(any(test, feature = "smoke"))]
pub(super) fn show(request: &Request) -> Delivery {
    let _ = (
        &request.silent,
        &request.kind,
        Delivery::Blocked,
        Delivery::Accepted,
    );
    Delivery::Simulated
}

#[test]
fn xml_never_interpolates_untrusted_fields_and_uses_system_audio() {
    let mut request = Request {
        id: "<tag>".into(),
        source: "<untrusted/>".into(),
        kind: "newMail".into(),
        silent: false,
    };
    let body = xml(&request);
    assert!(!body.contains("untrusted") && !body.contains("<tag>") && !body.contains("<audio"));
    request.silent = true;
    assert!(xml(&request).contains("silent=\"true\""));
}
