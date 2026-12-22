//! Test-only loopback servers and an independent, deterministic sync double.
use crate::mail::*;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    num::NonZeroU32,
    thread::{self, JoinHandle},
    time::Duration,
};

const TIMEOUT: Duration = Duration::from_secs(3);
/// One scripted session. Commands are fixed synthetic lines. Never echo client input.
pub(crate) struct Server {
    pub addr: SocketAddr,
    task: Option<JoinHandle<io::Result<()>>>,
}
fn line(reader: &mut BufReader<TcpStream>) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(1024).read_until(b'\n', &mut bytes)?;
    if !bytes.ends_with(b"\r\n") {
        return Err(io::Error::other("invalid fixture line"));
    }
    Ok(bytes)
}
impl Server {
    pub fn start(greeting: &'static str, steps: &'static [(&'static str, &'static str)]) -> Self {
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let task = thread::spawn(move || {
            let (socket, _) = listener.accept()?;
            socket.set_read_timeout(Some(TIMEOUT))?;
            socket.set_write_timeout(Some(TIMEOUT))?;
            let mut reader = BufReader::new(socket);
            reader.get_mut().write_all(greeting.as_bytes())?;
            for (command, reply) in steps {
                if line(&mut reader)? != command.as_bytes() {
                    return Err(io::Error::other("unexpected fixture command"));
                }
                reader.get_mut().write_all(reply.as_bytes())?;
            }
            Ok(())
        });
        Self {
            addr,
            task: Some(task),
        }
    }
    fn finish(mut self) {
        self.task.take().unwrap().join().unwrap().unwrap();
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            // Wake a listener when a test exits before connecting.
            let _ = TcpStream::connect_timeout(&self.addr, TIMEOUT);
            let _ = task.join();
        }
    }
}

pub(crate) fn imap() -> Server {
    Server::start(
        "* PREAUTH mock.invalid ready\r\n",
        &[
            (
                "a CAPABILITY\r\n",
                "* CAPABILITY IMAP4rev1 IDLE MOVE\r\na OK done\r\n",
            ),
            (
                "b SELECT INBOX\r\n",
                "* 1 EXISTS\r\n* OK [UIDVALIDITY 7] stable\r\nb OK [READ-WRITE] selected\r\n",
            ),
            (
                "c UID FETCH 1:* (UID FLAGS)\r\n",
                "* 1 FETCH (UID 11 FLAGS ())\r\nc OK done\r\n",
            ),
            ("d UID MOVE 11 Archive\r\n", "d NO move denied\r\n"),
            (
                "e UID STORE 11 +FLAGS (\\Deleted)\r\n",
                "e NO delete denied\r\n",
            ),
            ("f IDLE\r\n", "+ idling\r\n* BYE disconnected\r\n"),
        ],
    )
}
pub(crate) fn smtp() -> Server {
    Server::start(
        "220 mock.invalid ESMTP\r\n",
        &[
            (
                "EHLO local.invalid\r\n",
                "250-mock.invalid\r\n250 STARTTLS\r\n",
            ),
            ("MAIL FROM:<>\r\n", "530 5.7.0 TLS required\r\n"),
            ("STARTTLS\r\n", "454 4.7.0 TLS unavailable\r\n"),
            ("QUIT\r\n", "221 bye\r\n"),
        ],
    )
}
fn client(server: &Server) -> BufReader<TcpStream> {
    assert!(server.addr.ip().is_loopback());
    let socket = TcpStream::connect_timeout(&server.addr, TIMEOUT).unwrap();
    socket.set_read_timeout(Some(TIMEOUT)).unwrap();
    socket.set_write_timeout(Some(TIMEOUT)).unwrap();
    BufReader::new(socket)
}
fn exchange(reader: &mut BufReader<TcpStream>, request: &str, expected: &[&str]) {
    if !request.is_empty() {
        write!(reader.get_mut(), "{request}\r\n").unwrap();
    }
    for prefix in expected {
        assert!(line(reader).unwrap().starts_with(prefix.as_bytes()));
    }
}
#[test]
fn imap_uid_flags_rejected_operations_and_idle_disconnect() {
    let server = imap();
    let mut reader = client(&server);
    exchange(&mut reader, "", &["* PREAUTH"]);
    exchange(
        &mut reader,
        "a CAPABILITY",
        &["* CAPABILITY IMAP4rev1 IDLE MOVE", "a OK"],
    );
    exchange(
        &mut reader,
        "b SELECT INBOX",
        &["* 1 EXISTS", "* OK [UIDVALIDITY 7]", "b OK"],
    );
    exchange(
        &mut reader,
        "c UID FETCH 1:* (UID FLAGS)",
        &["* 1 FETCH (UID 11", "c OK"],
    );
    exchange(&mut reader, "d UID MOVE 11 Archive", &["d NO"]);
    exchange(&mut reader, "e UID STORE 11 +FLAGS (\\Deleted)", &["e NO"]);
    exchange(&mut reader, "f IDLE", &["+ idling", "* BYE"]);
    server.finish();
}
#[test]
fn smtp_refuses_envelope_and_tls_upgrade_without_accepting_data() {
    let server = smtp();
    let mut reader = client(&server);
    exchange(&mut reader, "", &["220"]);
    exchange(&mut reader, "EHLO local.invalid", &["250-", "250 STARTTLS"]);
    exchange(&mut reader, "MAIL FROM:<>", &["530"]);
    exchange(&mut reader, "STARTTLS", &["454"]);
    exchange(&mut reader, "QUIT", &["221"]);
    server.finish();
}

struct Fixture {
    scope: AccountScope,
    epoch: NonZeroU32,
    idle: bool,
    failure: Option<MailError>,
}
impl Fixture {
    fn new() -> Self {
        Self {
            scope: AccountScope {
                workspace_id: "default".to_owned().try_into().unwrap(),
                account_id: MailAccountId::generate(),
            },
            epoch: NonZeroU32::MIN,
            idle: true,
            failure: None,
        }
    }
}
impl SubmissionProbe for Fixture {
    fn check_submission(&mut self) -> Result<(), MailError> {
        self.failure.map_or(Ok(()), Err)
    }
}
impl MailConnector for Fixture {
    fn probe(&mut self) -> Result<MailCapabilities, MailError> {
        if let Some(error) = self.failure {
            return Err(error);
        }
        Ok(MailCapabilities {
            read: true,
            idle: self.idle,
            incremental_sync: true,
            smtp_submission: true,
            ..Default::default()
        })
    }
    fn sync(&mut self, cursor: Option<&SyncCursor>, limit: usize) -> Result<SyncBatch, MailError> {
        self.probe()?;
        if limit == 0 {
            return Err(MailError::InvalidConfiguration);
        }
        if cursor.is_some_and(|c| {
            c.scope != self.scope || c.folder != "INBOX" || c.uid_validity != self.epoch
        }) {
            return Err(MailError::SyncConflict);
        }
        let after = cursor.and_then(|c| c.last_uid);
        let mut uids = [11, 23]
            .into_iter()
            .filter_map(NonZeroU32::new)
            .filter(|uid| Some(*uid) > after);
        let messages: Vec<_> = uids
            .by_ref()
            .take(limit)
            .map(|uid| MailMessage {
                scope: self.scope.clone(),
                remote_id: RemoteMessageId {
                    folder: "INBOX".into(),
                    uid_validity: self.epoch,
                    uid,
                },
                subject: Some("Synthetic".into()),
                sender: None,
                received_at_ms: i64::from(uid.get()),
                flags: MailFlags::default(),
                notification_state: NotificationState::Pending,
            })
            .collect();
        let last_uid = messages.last().map(|m| m.remote_id.uid).or(after);
        Ok(SyncBatch {
            messages,
            has_more: uids.next().is_some(),
            next_cursor: SyncCursor {
                scope: self.scope.clone(),
                folder: "INBOX".into(),
                uid_validity: self.epoch,
                last_uid,
            },
        })
    }
    fn wait_for_idle(&mut self, _: Duration) -> Result<bool, MailError> {
        Ok(self.probe()?.idle)
    }
}
#[test]
fn paged_polling_is_idempotent_and_scoped() {
    let mut f = Fixture::new();
    f.idle = false;
    assert!(!f.wait_for_idle(Duration::ZERO).unwrap());
    let first = f.sync(None, 1).unwrap();
    assert!(first.has_more);
    let value = serde_json::to_value(&first.messages[0]).unwrap();
    assert_eq!(value["remoteId"]["uid"], 11);
    assert!(value.get("body").is_none());
    let second = f.sync(Some(&first.next_cursor), 1).unwrap();
    assert!(!second.has_more);
    let retry = f.sync(Some(&second.next_cursor), 1).unwrap();
    assert!(retry.messages.is_empty() && retry.next_cursor == second.next_cursor);
    let mut wrong = retry.next_cursor.clone();
    wrong.scope.account_id = MailAccountId::generate();
    assert!(matches!(
        f.sync(Some(&wrong), 1),
        Err(MailError::SyncConflict)
    ));
    f.epoch = NonZeroU32::new(2).unwrap();
    assert!(matches!(
        f.sync(Some(&retry.next_cursor), 1),
        Err(MailError::SyncConflict)
    ));
}
#[test]
fn probe_failures_return_only_categories() {
    let mut f = Fixture::new();
    for error in [
        MailError::InsecureTransport,
        MailError::CertificateMismatch,
        MailError::AuthenticationFailed,
    ] {
        f.failure = Some(error);
        assert_eq!(f.probe(), Err(error));
        assert_eq!(f.check_submission(), Err(error));
    }
    f.failure = None;
    assert!(f.check_submission().is_ok());
}
