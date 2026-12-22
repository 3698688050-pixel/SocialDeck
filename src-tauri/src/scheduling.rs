use crate::model::Site;
use std::time::{Duration, Instant};

pub const LOAD_TIMEOUT: Duration = Duration::from_secs(45);
const SAVE_DELAY: Duration = Duration::from_millis(350);
pub const IDLE_DELAY: Duration = Duration::from_secs(2);
const TRIM_DELAY: Duration = Duration::from_secs(5);
pub const RECHECK_DELAY: Duration = Duration::from_secs(30);
pub const RELEASE_DELAY: Duration = Duration::from_secs(120);
pub const COMPACT_DELAY: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryStage {
    LowerTarget,
    Trim,
    Release,
}

pub fn next_memory_step(
    hidden_since: Option<Instant>,
    defer_until: Option<Instant>,
    loading: bool,
    release_after: Option<Duration>,
    stage: MemoryStage,
) -> Option<(Instant, MemoryStage)> {
    let since = hidden_since?;
    if loading {
        return None;
    }
    let base_due = since
        + match stage {
            MemoryStage::LowerTarget => IDLE_DELAY,
            MemoryStage::Trim => TRIM_DELAY,
            MemoryStage::Release => release_after?,
        };
    let due = defer_until.map_or(base_due, |d| base_due.max(d));
    Some((due, stage))
}

/// Coalesce short bursts of switches. Only acknowledge a successful rename.
#[derive(Default)]
pub struct LastSite {
    persisted: Option<Site>,
    pending: Option<(Site, Instant)>,
    failed_site: Option<Site>,
}

impl LastSite {
    // Layout-only changes also need a write even when the focused site is unchanged.
    pub fn changed(&mut self, site: Site, now: Instant) {
        self.persisted = None;
        self.pending = Some((site, now + SAVE_DELAY));
    }
    pub fn select(&mut self, site: Site, now: Instant) {
        if self.persisted == Some(site) {
            self.pending = None;
            self.failed_site = None;
        } else if !self.pending.is_some_and(|(s, _)| s == site) {
            self.pending = Some((site, now + SAVE_DELAY));
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.pending.map(|(_, due)| due)
    }
    pub fn failed(&self) -> bool {
        self.failed_site.is_some()
    }

    pub fn flush(&mut self, write: impl FnOnce(Site) -> bool) {
        let Some((site, _)) = self.pending.take() else {
            return;
        };
        if write(site) {
            self.persisted = Some(site);
            self.failed_site = None;
        } else {
            self.failed_site = Some(site);
        }
    }

    /// On shutdown, flush either a pending selection or a previously failed write.
    pub fn flush_on_exit(&mut self, write: impl FnOnce(Site) -> bool) {
        let Some(site) = self.pending.take().map(|(s, _)| s).or(self.failed_site) else {
            return;
        };
        if write(site) {
            self.persisted = Some(site);
            self.failed_site = None;
        } else {
            self.failed_site = Some(site);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapid_choices_commit_only_the_last_and_skip_a_round_trip() {
        let start = Instant::now();
        let mut state = LastSite::default();
        for i in 0..200 {
            let now = start + Duration::from_millis(i * 40);
            assert!(state.deadline().is_none_or(|due| due > now));
            state.select(Site::ALL[i as usize % 4], now);
        }
        let mut writes = vec![];
        state.flush(|s| {
            writes.push(s);
            true
        });
        assert_eq!(writes, [Site::Telegram]);
        state.select(Site::X, start);
        state.select(Site::Telegram, start);
        assert!(state.deadline().is_none());
        state.flush(|_| panic!("already persisted"));
    }

    #[test]
    fn failed_write_can_be_retried_and_exit_can_flush_immediately() {
        let now = Instant::now();
        let mut state = LastSite::default();
        state.select(Site::X, now);
        state.flush(|_| false);
        assert!(state.failed());
        assert!(state.deadline().is_none());
        state.select(Site::X, now);
        assert_eq!(state.deadline(), Some(now + SAVE_DELAY));
        state.flush(|site| site == Site::X);
        assert!(!state.failed());
    }

    #[test]
    fn failed_debounce_write_retries_on_normal_exit_with_real_files() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "SocialDeck-lastsite-{}-{}",
            std::process::id(),
            unique
        ));
        std::fs::create_dir_all(&root).unwrap();
        let blocker = root.join("last-site");
        std::fs::create_dir(&blocker).unwrap();

        let now = Instant::now();
        let mut state = LastSite::default();
        state.select(Site::Telegram, now);
        state.flush(|site| site.save(&root).is_ok());
        assert!(state.failed());
        assert!(state.deadline().is_none());
        assert_eq!(Site::restore(&root), Site::Whatsapp);

        std::fs::remove_dir(&blocker).unwrap();
        state.flush_on_exit(|site| site.save(&root).is_ok());
        assert!(!state.failed());
        assert_eq!(Site::restore(&root), Site::Telegram);

        // Already persisted on exit: subsequent exit flush is a no-op.
        state.flush_on_exit(|_| panic!("already persisted"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn background_memory_stages_progress_monotonically_without_polling() {
        let t0 = Instant::now();
        use MemoryStage::*;
        for (stage, delay) in [
            (LowerTarget, IDLE_DELAY),
            (Trim, TRIM_DELAY),
            (Release, RELEASE_DELAY),
        ] {
            assert_eq!(
                next_memory_step(None, None, false, Some(RELEASE_DELAY), stage),
                None
            );
            assert_eq!(
                next_memory_step(Some(t0), None, true, Some(RELEASE_DELAY), stage),
                None
            );
            assert_eq!(
                next_memory_step(Some(t0), None, false, Some(RELEASE_DELAY), stage),
                Some((t0 + delay, stage))
            );
        }
        assert_eq!(next_memory_step(Some(t0), None, false, None, Release), None);
        assert_eq!(
            next_memory_step(Some(t0), None, false, Some(COMPACT_DELAY), Release),
            Some((t0 + COMPACT_DELAY, Release))
        );
        let deferred = t0 + RELEASE_DELAY + RECHECK_DELAY;
        assert_eq!(
            next_memory_step(
                Some(t0),
                Some(deferred),
                false,
                Some(RELEASE_DELAY),
                Release
            ),
            Some((deferred, Release))
        );
    }
}
