//! Only native notification metadata is consumed. Never inspect the page or notification body.
use super::*;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::{Arc, Mutex},
};
use webview2_com::{
    Microsoft::Web::WebView2::Win32::*, NotificationReceivedEventHandler,
    PermissionRequestedEventHandler,
};
use windows_core::{Interface, PWSTR};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    NotLoaded,
    Unavailable,
    Waiting,
    Requested,
    Granted,
    Denied,
    Revoked,
    Received,
    NoIdentity,
}
pub struct Notice {
    pub key: String,
    pub silent: bool,
    revision: u64,
}
#[derive(Clone)]
pub struct Gate(Arc<Mutex<Access>>);
struct Access {
    permission: Permission,
    state: State,
    revision: u64,
    supported: bool,
}
impl Gate {
    pub fn new(permission: Permission) -> Self {
        Self(Arc::new(Mutex::new(Access {
            permission,
            state: State::Unavailable,
            revision: 0,
            supported: false,
        })))
    }
    pub fn state(&self) -> State {
        self.0.lock().map(|g| g.state).unwrap_or(State::Unavailable)
    }
    pub fn accepts(&self, notice: &Notice) -> bool {
        self.0.lock().is_ok_and(|g| {
            g.supported && g.permission == Permission::Allow && g.revision == notice.revision
        })
    }
    pub fn change(&self, permission: Permission) {
        if let Ok(mut g) = self.0.lock() {
            if g.permission == permission {
                return;
            }
            g.permission = permission;
            g.revision += 1;
            g.update();
        }
    }
    fn requested(&self, valid: bool) -> bool {
        let Ok(mut g) = self.0.lock() else {
            return false;
        };
        if !valid || !g.supported {
            return false;
        }
        match g.permission {
            Permission::Allow => {
                g.state = State::Granted;
                true
            }
            Permission::Unset => {
                g.state = State::Requested;
                false
            }
            _ => false,
        }
    }
    fn notice(&self, tag: &str, timestamp: f64, silent: bool) -> Option<Notice> {
        let mut g = self.0.lock().ok()?;
        if !g.supported || g.permission != Permission::Allow {
            return None;
        }
        let mut digest = DefaultHasher::new();
        if !tag.is_empty() {
            tag.hash(&mut digest);
        } else if timestamp.is_finite() && timestamp > 0.0 {
            timestamp.to_bits().hash(&mut digest);
        } else {
            g.state = State::NoIdentity;
            return None;
        }
        g.state = State::Received;
        Some(Notice {
            key: format!("{:016x}", digest.finish()),
            silent,
            revision: g.revision,
        })
    }
}
impl Access {
    fn update(&mut self) {
        self.state = if !self.supported {
            State::Unavailable
        } else {
            match self.permission {
                Permission::Deny => State::Denied,
                Permission::Revoked => State::Revoked,
                _ => State::Waiting,
            }
        };
    }
}
fn allowed(site: Site, url: &str) -> bool {
    let Ok(url) = tauri::Url::parse(url) else {
        return false;
    };
    #[cfg(feature = "smoke")]
    if let Some(local) = crate::smoke::local_url(site) {
        return local.origin() == url.origin();
    }
    site.allows(&url)
}
/// Runs on the controller's UI thread. Missing optional interfaces disable forwarding only.
pub fn install(core: &ICoreWebView2, site: Site, gate: Gate, emit: impl Fn(Notice) + 'static) {
    let permission = gate.clone();
    let forward = gate.clone();
    let attach = || -> windows_core::Result<()> {
        let mut token = 0;
        // SAFETY: COM event arguments and allocated PWSTRs are consumed on the UI thread.
        unsafe {
            core.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = Default::default();
                    args.PermissionKind(&mut kind)?;
                    if kind != COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS {
                        return Ok(());
                    }
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                    let Ok(options) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>()
                    else {
                        return Ok(());
                    };
                    options.SetSavesInProfile(false)?;
                    let mut uri = PWSTR::null();
                    args.Uri(&mut uri)?;
                    if permission.requested(allowed(site, &webview2_com::take_pwstr(uri))) {
                        args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            core.cast::<ICoreWebView2_24>()?.add_NotificationReceived(
                &NotificationReceivedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    args.SetHandled(true)?;
                    let mut origin = PWSTR::null();
                    args.SenderOrigin(&mut origin)?;
                    if !allowed(site, &webview2_com::take_pwstr(origin)) {
                        return Ok(());
                    }
                    let notification = args.Notification()?;
                    let mut tag = PWSTR::null();
                    notification.Tag(&mut tag)?;
                    let tag = webview2_com::take_pwstr(tag);
                    let mut timestamp = 0.;
                    notification.Timestamp(&mut timestamp)?;
                    let mut silent = Default::default();
                    notification.IsSilent(&mut silent)?;
                    if let Some(event) = forward.notice(&tag, timestamp, silent.as_bool()) {
                        emit(event);
                    }
                    Ok(())
                })),
                &mut token,
            )?;
        }
        Ok(())
    };
    if attach().is_ok() {
        if let Ok(mut g) = gate.0.lock() {
            g.supported = true;
            g.update();
        }
    }
}

#[test]
fn permission_requires_origin_and_current_grant() {
    let gate = Gate::new(Permission::Unset);
    assert!(!gate.requested(true));
    assert_eq!(gate.state(), State::Unavailable);
    gate.0.lock().unwrap().supported = true;
    assert!(!gate.requested(true));
    assert_eq!(gate.state(), State::Requested);
    gate.change(Permission::Deny);
    assert!(!gate.requested(true));
    assert_eq!(gate.state(), State::Denied);
    gate.change(Permission::Allow);
    assert!(!gate.requested(allowed(Site::X, "https://x.com.invalid/")));
    assert!(gate.requested(true));
    assert!(gate.notice("", 0., false).is_none());
    let old = gate.notice("synthetic", 1., false).unwrap();
    assert!(gate.accepts(&old));
    assert!(!old.key.contains("synthetic"));
    gate.change(Permission::Revoked);
    assert!(!gate.accepts(&old));
    assert_eq!(gate.state(), State::Revoked);
    gate.change(Permission::Allow);
    assert!(!gate.accepts(&old));
}
