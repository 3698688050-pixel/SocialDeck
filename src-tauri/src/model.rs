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
}

impl Site {
    pub const ALL: [Site; 4] = [Site::Whatsapp, Site::X, Site::Instagram, Site::Telegram];
    pub fn label(self) -> &'static str {
        ["whatsapp", "x", "instagram", "telegram"][self as usize]
    }
    pub fn host(self) -> &'static str {
        [
            "web.whatsapp.com",
            "x.com",
            "www.instagram.com",
            "web.telegram.org",
        ][self as usize]
    }
    pub fn home(self) -> Url {
        Url::parse(&format!("https://{}/", self.host())).expect("fixed site URL")
    }
    pub fn allows(self, url: &Url) -> bool {
        url.scheme() == "https"
            && url.port_or_known_default() == Some(443)
            && url.host_str() == Some(self.host())
            && url.username().is_empty()
            && url.password().is_none()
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
        let tmp = root.join("last-site.tmp");
        fs::write(&tmp, self.label())?;
        fs::rename(tmp, root.join("last-site"))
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
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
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
    pub rail: u32,
    pub width: u32,
    pub height: u32,
}
impl Layout {
    pub fn new(size: PhysicalSize<u32>, scale: f64) -> Option<Self> {
        let rail = (112.0 * scale).round() as u32;
        (size.width > rail && size.height > 0 && rail > 0).then_some(Self {
            rail,
            width: size.width,
            height: size.height,
        })
    }
    pub fn bounds(self, shell: bool) -> Rect {
        let (x, w) = if shell {
            (0, self.rail)
        } else {
            (self.rail, self.width - self.rail)
        };
        Rect {
            position: PhysicalPosition::new(x as i32, 0).into(),
            size: PhysicalSize::new(w, self.height).into(),
        }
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
    fn fixed_profiles_and_selection() {
        for s in Site::ALL {
            assert_eq!(Site::from_saved(s.label()), s);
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
            assert_eq!(
                l.bounds(false).position.to_physical::<i32>(scale).x,
                rail as i32
            );
            assert_eq!(
                l.bounds(false).size.to_physical::<u32>(scale).width + rail,
                1073
            );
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
