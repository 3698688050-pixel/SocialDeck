use crate::{
    model::{Layout, Phase, Site},
    workspace::{Pane, Workspace},
};
use serde::{Deserialize, Serialize};
use tauri::{PhysicalPosition, PhysicalSize, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Split { site: Site },
    Focus { site: Site },
    Retry { site: Site },
    Swap,
    Single,
    Ratio { value: u8 },
    Back,
    Forward,
    Reload,
    Home,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaneState {
    pub site: Site,
    pub phase: Phase,
    pub host: String,
    pub can_back: bool,
    pub can_forward: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct State {
    pub split: bool,
    pub collapsed: bool,
    pub focus: Pane,
    pub ratio: u8,
    pub panes: Vec<PaneState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deck {
    pub left: Site,
    pub right: Site,
    pub split: bool,
    pub focus: Pane,
    pub ratio: u8,
}
impl Deck {
    pub fn restore(space: &Workspace) -> Self {
        let mut state = Self {
            left: space.left,
            right: space.right,
            split: space.split,
            focus: space.focus,
            ratio: space.ratio_percent,
        };
        if !state.split {
            state.pick(space.last_site);
        }
        state
    }
    pub fn store(self, space: &mut Workspace) {
        space.left = self.left;
        space.right = self.right;
        space.focus = self.focus;
        space.split = self.split;
        space.ratio_percent = self.ratio;
        space.last_site = self.focused();
    }
    pub fn focused(self) -> Site {
        if self.split && self.focus == Pane::Right {
            self.right
        } else {
            self.left
        }
    }
    pub fn sites(self) -> impl Iterator<Item = Site> {
        std::iter::once(self.left).chain(self.split.then_some(self.right))
    }
    pub fn contains(self, site: Site) -> bool {
        self.sites().any(|s| s == site)
    }
    pub fn pick(&mut self, site: Site) {
        if !self.split {
            if site == self.right {
                self.right = self.left;
            }
            self.left = site;
            self.focus = Pane::Left;
        } else if site == self.left {
            self.focus = Pane::Left;
        } else if site == self.right {
            self.focus = Pane::Right;
        } else if self.focus == Pane::Left {
            self.left = site;
        } else {
            self.right = site;
        }
    }
    pub fn change(&mut self, action: Action) -> Result<(), &'static str> {
        match action {
            Action::Split { site } if !self.split && site != self.left => {
                self.right = site;
                self.split = true;
                self.ratio = 50;
                self.focus = Pane::Left;
            }
            Action::Focus { site } if self.contains(site) => self.pick(site),
            Action::Swap if self.split => {
                std::mem::swap(&mut self.left, &mut self.right);
                self.focus = if self.focus == Pane::Left {
                    Pane::Right
                } else {
                    Pane::Left
                };
            }
            Action::Single if self.split => {
                let site = self.focused();
                self.split = false;
                self.pick(site);
            }
            Action::Ratio { value } if self.split && (1..100).contains(&value) => {
                self.ratio = value
            }
            _ => return Err("invalid_deck_action"),
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
impl Frame {
    pub fn rect(self) -> Rect {
        Rect {
            position: PhysicalPosition::new(self.x as i32, self.y as i32).into(),
            size: PhysicalSize::new(self.width, self.height).into(),
        }
    }
}
impl Layout {
    fn px(self, logical: f64) -> u32 {
        (logical * self.scale).round() as u32
    }
    pub fn collapsed(self, deck: Deck) -> bool {
        deck.split && self.width - self.rail < self.px(850.)
    }
    // Round edges in physical pixels. Give the remainder to the right pane, so
    // fractional DPI never accumulates a gap or overlaps the draggable gutter.
    pub fn frame(self, deck: Deck, site: Site) -> Option<Frame> {
        if !deck.contains(site) {
            return None;
        }
        let width = self.width - self.rail;
        let (offset, span) = if !deck.split || self.collapsed(deck) {
            if site != deck.focused() {
                return None;
            }
            (0, width)
        } else {
            let gap = self.px(10.);
            let available = width - gap;
            let minimum = self.px(420.).min(available / 2);
            let left = ((available as f64 * deck.ratio as f64 / 100.).round() as u32)
                .clamp(minimum, available - minimum);
            if site == deck.left {
                (0, left)
            } else {
                (left + gap, available - left)
            }
        };
        let inset = self.px(3.);
        let y = self.px(52.);
        if span <= 2 * inset || self.height <= y + inset {
            return None;
        }
        Some(Frame {
            x: self.rail + offset + inset,
            y,
            width: span - 2 * inset,
            height: self.height - y - inset,
        })
    }

    /// Content frame for the embedded isolated webmail WebView inside the main window,
    /// excluding the left platform rail and the mail header bar.
    pub fn mail_frame(self, top_bar_logical: u32) -> Option<Frame> {
        let span = self.width.checked_sub(self.rail)?;
        let inset = self.px(3.);
        let top = self.px(top_bar_logical.clamp(36, 160) as f64);
        if span <= 2 * inset || self.height <= top + inset {
            return None;
        }
        Some(Frame {
            x: self.rail + inset,
            y: top,
            width: span - 2 * inset,
            height: self.height - top - inset,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn deck() -> Deck {
        Deck {
            left: Site::Whatsapp,
            right: Site::Instagram,
            split: true,
            focus: Pane::Left,
            ratio: 50,
        }
    }
    #[test]
    fn dpi_boundaries_collapse_and_restore() {
        for scale in [1., 1.25, 1.5] {
            let mut d = deck();
            for (w, h) in [
                (960, 640),
                (1440, 900),
                (1920, 1080),
                (1440, 900),
                (960, 640),
            ] {
                let l = Layout::new(
                    PhysicalSize::new((w as f64 * scale) as u32, (h as f64 * scale) as u32),
                    scale,
                )
                .unwrap();
                for ratio in [1, 30, 50, 70, 99] {
                    d.ratio = ratio;
                    let a = l.frame(d, d.left).unwrap();
                    assert_eq!(a.x, l.rail + l.px(3.));
                    assert_eq!(a.y, l.px(52.));
                    assert_eq!(a.height + a.y + l.px(3.), l.height);
                    if w == 960 {
                        assert!(l.collapsed(d));
                        assert!(l.frame(d, d.right).is_none());
                        assert_eq!(a.x + a.width + l.px(3.), l.width);
                    } else {
                        let b = l.frame(d, d.right).unwrap();
                        assert_eq!(a.x + a.width + l.px(10.) + 2 * l.px(3.), b.x);
                        assert_eq!(b.x + b.width + l.px(3.), l.width);
                        assert!(a.width.min(b.width) + 2 * l.px(3.) >= l.px(420.));
                    }
                }
            }
        }
    }
    #[test]
    fn picks_existing_pane_before_replacing_and_preserves_focus_on_swap() {
        let mut d = deck();
        d.pick(Site::Instagram);
        assert_eq!(d.focus, Pane::Right);
        d.pick(Site::X);
        assert_eq!(d.left, Site::Whatsapp);
        d.change(Action::Swap).unwrap();
        assert_eq!(d.focus, Pane::Left);
        assert_eq!(d.focused(), Site::X);
        d.change(Action::Single).unwrap();
        assert_eq!(d.sites().collect::<Vec<_>>(), [Site::X]);
        assert!(d.change(Action::Split { site: Site::X }).is_err());
        d.change(Action::Split {
            site: Site::Telegram,
        })
        .unwrap();
        assert_eq!(d.ratio, 50);
    }
    #[test]
    fn mail_frame_scales_with_dpi_and_fits_narrow_window() {
        for scale in [1., 1.25, 1.5] {
            for (w, h) in [(960, 640), (1440, 900)] {
                let l = Layout::new(
                    PhysicalSize::new((w as f64 * scale) as u32, (h as f64 * scale) as u32),
                    scale,
                )
                .unwrap();
                let frame = l.mail_frame(88).unwrap();
                assert_eq!(frame.x, l.rail + l.px(3.));
                assert_eq!(frame.y, l.px(88.));
                assert_eq!(frame.x + frame.width + l.px(3.), l.width);
                assert_eq!(frame.y + frame.height + l.px(3.), l.height);
            }
        }
        let tiny = Layout::new(PhysicalSize::new(120, 40), 1.0).unwrap();
        assert!(tiny.mail_frame(88).is_none());
    }
}
