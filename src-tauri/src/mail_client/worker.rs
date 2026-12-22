use super::*;
use std::sync::mpsc::{Receiver, RecvTimeoutError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Update {
    Synced { count: usize, has_more: bool },
    Polling(Duration),
    Reconnecting { reason: MailError, delay: Duration },
}
/// Caller owns the worker thread and receives only status metadata. Never retries SMTP.
pub struct Monitor<'a> {
    mailbox: Imap<'a>,
    poll: Duration,
    idle: Duration,
}
impl<'a> Monitor<'a> {
    pub fn new(mailbox: Imap<'a>, poll: Duration) -> Self {
        Self {
            mailbox,
            poll: poll.clamp(Duration::from_secs(30), Duration::from_secs(900)),
            idle: Duration::from_secs(30),
        }
    }
    pub fn sync_page(&mut self, index: &mut Index) -> Result<SyncBatch> {
        self.sync_checked(index, None)
    }
    fn sync_checked(
        &mut self,
        index: &mut Index,
        cancel: Option<&Receiver<()>>,
    ) -> Result<SyncBatch> {
        let account = self.mailbox.client.account;
        index.verify(account)?;
        let old = index.cursor(&account.scope, &self.mailbox.folder)?;
        let batch = self.mailbox.sync(old.as_ref(), 50)?;
        if let Some(stop) = cancel {
            pause(stop, Duration::ZERO)?;
        }
        index.commit(old.as_ref(), &batch)?;
        Ok(batch)
    }
    pub fn run(
        &mut self,
        index: &mut Index,
        cancel: &Receiver<()>,
        mut notify: impl FnMut(Update),
    ) -> Result<()> {
        let mut failures = 0;
        loop {
            pause(cancel, Duration::ZERO)?;
            let result = self.cycle(index, cancel, &mut notify);
            match result {
                Ok(()) => failures = 0,
                Err(reason @ (IdleDisconnected | ServerUnavailable)) if failures < 6 => {
                    self.mailbox.disconnect();
                    let delay = Duration::from_secs(1 << failures);
                    failures += 1;
                    notify(Update::Reconnecting { reason, delay });
                    pause(cancel, delay)?;
                }
                Err(error) => {
                    self.mailbox.disconnect();
                    return Err(error);
                }
            }
        }
    }
    fn cycle(
        &mut self,
        index: &mut Index,
        cancel: &Receiver<()>,
        notify: &mut impl FnMut(Update),
    ) -> Result<()> {
        // At most four pages per wake, including outage recovery.
        let mut more = false;
        for _ in 0..4 {
            pause(cancel, Duration::ZERO)?;
            let batch = self.sync_checked(index, Some(cancel))?;
            more = batch.has_more;
            notify(Update::Synced {
                count: batch.messages.len(),
                has_more: more,
            });
            if !more {
                break;
            }
        }
        pause(cancel, Duration::ZERO)?;
        if !more && self.mailbox.probe()?.idle {
            self.mailbox.wait_for_idle(self.idle)?;
            if self.mailbox.probe()?.idle {
                return Ok(());
            }
        }
        notify(Update::Polling(self.poll));
        pause(cancel, self.poll)
    }
}
fn pause(cancel: &Receiver<()>, wait: Duration) -> Result<()> {
    match cancel.recv_timeout(wait) {
        Err(RecvTimeoutError::Timeout) => Ok(()),
        _ => Err(Cancelled),
    }
}
