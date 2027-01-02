use serde::{Deserialize, Serialize};
use std::{fs, path::Path};
use tauri::{PhysicalPosition, PhysicalSize, Rect, Url};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Site {
    Whatsapp,
    X,
    Instagram,
    Telegram,
    Muse,
}

impl Site {
    // The notification schema and existing profile indices use this stable prefix.
    pub const SOCIAL: [Site; 4] = [Site::Whatsapp, Site::X, Site::Instagram, Site::Telegram];
    pub const ALL: [Site; 5] = [
        Self::Whatsapp,
        Self::X,
        Self::Instagram,
        Self::Telegram,
        Self::Muse,
    ];
    pub const COUNT: usize = Self::ALL.len();
    pub fn label(self) -> &'static str {
        ["whatsapp", "x", "instagram", "telegram", "muse"][self as usize]
    }
    pub fn host(self) -> &'static str {
        [
            "web.whatsapp.com",
            "x.com",
            "www.instagram.com",
            "web.telegram.org",
            "muse.ai",
        ][self as usize]
    }
    pub fn home(self) -> Url {
        Url::parse(&format!("https://{}/", self.host())).expect("fixed site URL")
    }
    pub fn allows(self, url: &Url) -> bool {
        #[cfg(feature = "smoke")]
        if let Some(test) = crate::smoke::local_url(self) {
            return url.origin() == test.origin()
                && (url.path() == test.path()
                    || url
                        .path()
                        .strip_prefix(test.path())
                        .is_some_and(|rest| rest.starts_with('/')));
        }
        Self::secure_origin(url)
            && (url.host_str() == Some(self.host()) || self.allows_sign_in(url))
    }
    fn secure_origin(url: &Url) -> bool {
        url.scheme() == "https"
            && url.port_or_known_default() == Some(443)
            && url.username().is_empty()
            && url.password().is_none()
    }
    // Google is a popup-only origin. Never grant it main-view or notification access.
    pub fn google_login(self, url: &Url) -> bool {
        #[cfg(feature = "smoke")]
        if let Some(test) = crate::smoke::local_url(self) {
            return self == Self::Muse && test.join("/muse/google").as_ref() == Ok(url);
        }
        self == Self::Muse
            && Self::secure_origin(url)
            && url.host_str() == Some("accounts.google.com")
    }
    pub fn muse_origin(self, url: &Url) -> bool {
        #[cfg(feature = "smoke")]
        if crate::smoke::local_url(self).is_some() {
            return self == Self::Muse && self.allows(url) && !self.google_login(url);
        }
        self == Self::Muse
            && Self::secure_origin(url)
            && matches!(url.host_str(), Some("muse.ai" | "auth.muse.ai"))
    }
    // A link shim is not an authentication origin. Inspect exactly one decoded
    // destination and still validate every subsequent WebView navigation.
    pub fn meta_link_target(self, url: &Url) -> Option<Url> {
        if self != Self::Muse {
            return None;
        }
        let relay =
            Self::secure_origin(url) && url.host_str() == Some("l.meta.ai") && url.path() == "/";
        #[cfg(feature = "smoke")]
        let relay = crate::smoke::local_url(self).map_or(relay, |test| {
            url.origin() == test.origin() && url.path() == "/muse/relay"
        });
        if !relay {
            return None;
        }
        let mut targets = url.query_pairs().filter(|(key, _)| key == "u");
        let (_, value) = targets.next()?;
        if targets.next().is_some() {
            return None;
        }
        Url::parse(&value).ok()
    }
    pub fn google_entry(self, url: &Url) -> bool {
        self.google_login(url)
            || self
                .meta_link_target(url)
                .is_some_and(|target| self.google_login(&target))
    }
    pub fn allows_auth_window(self, url: &Url) -> bool {
        if self.google_entry(url) {
            return true;
        }
        #[cfg(feature = "smoke")]
        if let Some(test) = crate::smoke::local_url(self) {
            return self == Self::Muse && test.join("/muse/login").as_ref() == Ok(url);
        }
        self.allows(url) && self.is_auth_host(url)
    }
    fn is_auth_host(self, url: &Url) -> bool {
        self == Self::Muse && matches!(url.host_str(), Some("auth.muse.ai" | "auth.meta.com"))
    }
    fn allows_sign_in(self, url: &Url) -> bool {
        match (self, url.host_str()) {
            (Self::Muse, Some("www.facebook.com" | "www.instagram.com")) => {
                matches!(url.path(), "/aymh/redirect-cycle" | "/aymh/redirect-cycle/")
            }
            _ => self.is_auth_host(url),
        }
    }
    fn from_saved(value: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|s| s.label() == value.trim())
            .unwrap_or(Self::Whatsapp)
    }
    pub fn restore(root: &Path) -> Self {
        Self::from_saved(&fs::read_to_string(root.join("last-site")).unwrap_or_default())
    }
    pub fn save(self, root: &Path) -> std::io::Result<()> {
        crate::storage::replace(&root.join("last-site"), self.label().as_bytes())
    }
}

pub fn local(url: &Url) -> bool {
    url.origin().ascii_serialization() == "http://tauri.localhost"
        && matches!(url.path(), "/" | "/index.html")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Creating,
    Loading,
    Partial,
    Ready,
    Failed,
    Crashed,
    Unresponsive,
    Timeout,
    Storage,
    Display,
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Panel {
    Rail,
    Settings,
    Mail,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub glass_transition: crate::transition::Mode,
    pub mail_entry_mode: &'static str,
    pub deck: crate::deck::State,
    pub workspace: crate::workspace::WorkspaceId,
    pub active: Option<Site>,
    pub target: Site,
    pub phase: Phase,
    pub host: String,
    pub blocked: Option<String>,
    pub saved: bool,
    pub panel: Panel,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub scale: f64,
    pub rail: u32,
    pub width: u32,
    pub height: u32,
}
impl Layout {
    pub fn new(size: PhysicalSize<u32>, scale: f64) -> Option<Self> {
        let rail = (112.0 * scale).round() as u32;
        (size.width > rail && size.height > 0 && rail > 0).then_some(Self {
            scale,
            rail,
            width: size.width,
            height: size.height,
        })
    }
    pub fn full(self) -> Rect {
        Rect {
            position: PhysicalPosition::new(0, 0).into(),
            size: PhysicalSize::new(self.width, self.height).into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn origins_are_exact() {
        for s in Site::ALL {
            assert!(s.allows(&s.home()));
            for u in [
                format!("http://{}/", s.host()),
                format!("https://{}:8443/", s.host()),
                format!("https://{}.invalid/", s.host()),
                format!("https://name@{}/", s.host()),
                "http://tauri.localhost/".into(),
            ] {
                assert!(!s.allows(&Url::parse(&u).unwrap()));
            }
            assert!(!local(&s.home()));
        }
        assert!(local(
            &Url::parse("http://tauri.localhost/index.html").unwrap()
        ));
        assert!(!local(
            &Url::parse("http://tauri.localhost.invalid/").unwrap()
        ));
    }
    #[test]
    fn muse_auth_is_limited_to_the_exact_login_origin() {
        for raw in [
            "https://auth.muse.ai/",
            "https://auth.meta.com/login/",
            "https://auth.meta.com/aymh/redirect-cycle/",
        ] {
            let login = Url::parse(raw).unwrap();
            assert!(Site::Muse.allows(&login));
            assert!(Site::Muse.allows_auth_window(&login));
            assert!(Site::SOCIAL
                .iter()
                .all(|s| !s.allows(&login) && !s.allows_auth_window(&login)));
        }
        assert!(!Site::Muse.allows_auth_window(&Site::Muse.home()));
        for host in ["www.facebook.com", "www.instagram.com"] {
            let url = Url::parse(&format!("https://{host}/aymh/redirect-cycle/")).unwrap();
            assert!(Site::Muse.allows(&url));
            assert!(!Site::Muse.allows_auth_window(&url));
            assert!(!Site::Muse.allows(&url.join("/").unwrap()));
            assert!(!Site::Muse.allows(&url.join("other").unwrap()));
        }
        for other in [
            "http://auth.meta.com/",
            "https://auth.meta.com.invalid/",
            "https://other.meta.com/",
            "https://auth.meta.com:8443/",
            "https://user@auth.meta.com/",
            "http://auth.muse.ai/",
            "https://auth.muse.ai.invalid/",
            "https://other.muse.ai/",
            "https://auth.muse.ai:8443/",
            "https://user@auth.muse.ai/",
        ] {
            let url = Url::parse(other).unwrap();
            assert!(!Site::Muse.allows(&url));
            assert!(!Site::Muse.allows_auth_window(&url));
        }
    }
    #[test]
    fn muse_link_shim_is_only_for_google_login() {
        let relay = Url::parse("https://l.meta.ai/?u=https%3A%2F%2Faccounts.google.com%2Fo%2Foauth2%2Fv2%2Fauth%3Fscope%3Demail%26state%3Dtest&h=test").unwrap();
        assert!(Site::Muse.allows_auth_window(&relay));
        assert!(!Site::Muse.allows(&relay));
        assert!(!Site::Muse.google_login(&relay));
        assert!(Site::SOCIAL.iter().all(|s| !s.allows_auth_window(&relay)));
        for raw in [
            "https://l.meta.ai/",
            "http://l.meta.ai/?u=https://accounts.google.com/",
            "https://l.meta.ai.invalid/?u=https://accounts.google.com/",
            "https://l.meta.ai:8443/?u=https://accounts.google.com/",
            "https://l.meta.ai/other?u=https://accounts.google.com/",
            "https://l.meta.ai/?u=https://accounts.google.com/&u=https://example.org/",
            "https://l.meta.ai/?u=https://example.org/&%75=https://accounts.google.com/",
            "https://l.meta.ai/?u=https://accounts.google.com.invalid/",
            "https://l.meta.ai/?u=https://accounts.google.com@example.org/",
            "https://l.meta.ai/?u=http://accounts.google.com/",
            "https://l.meta.ai/?u=https://mail.google.com/",
            "https://l.meta.ai/?u=javascript:void(0)",
        ] {
            assert!(
                !Site::Muse.allows_auth_window(&Url::parse(raw).unwrap()),
                "{raw}"
            );
        }
    }
    #[test]
    fn google_is_a_muse_popup_only_not_a_main_view_origin() {
        for raw in [
            "https://accounts.google.com/o/oauth2/v2/auth?scope=email",
            "https://accounts.google.com:443/signin/v2/identifier",
        ] {
            let url = Url::parse(raw).unwrap();
            assert!(Site::Muse.allows_auth_window(&url));
            assert!(!Site::Muse.allows(&url));
            assert!(Site::SOCIAL.iter().all(|s| !s.allows_auth_window(&url)));
        }
        for raw in [
            "http://accounts.google.com/",
            "https://accounts.google.com.invalid/",
            "https://accounts.google.com@invalid.example/",
            "https://user@accounts.google.com/",
            "https://accounts.google.com:8443/",
            "https://drive.google.com/",
            "https://mail.google.com/",
            "https://google.com/",
            "about:blank#other",
            "data:text/html,test",
            "javascript:void(0)",
        ] {
            assert!(
                !Site::Muse.allows_auth_window(&Url::parse(raw).unwrap()),
                "{raw}"
            );
        }
    }
    #[test]
    fn fixed_profiles_and_selection() {
        assert_eq!(Site::Muse.home().as_str(), "https://muse.ai/");
        assert!(Site::ALL.starts_with(&Site::SOCIAL));
        for (index, site) in Site::ALL.into_iter().enumerate() {
            assert_eq!(site as usize, index);
            assert_eq!(serde_json::to_value(site).unwrap(), site.label());
            assert_eq!(Site::from_saved(site.label()), site);
        }
        for bad in ["", "../x", "not-a-site"] {
            assert_eq!(Site::from_saved(bad), Site::Whatsapp);
        }
    }
    #[test]
    fn dpi_and_minimize() {
        for (scale, rail) in [(1., 112), (1.25, 140), (1.5, 168), (1.75, 196)] {
            let l = Layout::new(PhysicalSize::new(1073, 640), scale).unwrap();
            assert_eq!(l.rail, rail);
            assert_eq!(l.full().size.to_physical::<u32>(scale).width, 1073);
        }
        let l = Layout::new(PhysicalSize::new(1440, 900), 1.0).unwrap();
        let full = l.full();
        assert_eq!(
            full.position.to_physical::<i32>(1.0),
            PhysicalPosition::new(0, 0)
        );
        assert_eq!(
            full.size.to_physical::<u32>(1.0),
            PhysicalSize::new(1440, 900)
        );
        assert!(Layout::new(PhysicalSize::new(0, 0), 1.).is_none());
        assert!(Layout::new(PhysicalSize::new(100, 500), 1.5).is_none());
    }
}
