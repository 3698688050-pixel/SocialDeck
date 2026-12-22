//! Ephemeral CA, loopback sockets and synthetic identities. Never install a trust root.
use super::*;
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use rusqlite::Connection;
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::Instant,
};

#[derive(Default)]
struct Synthetic {
    reads: AtomicUsize,
    tokens: AtomicUsize,
}
impl CredentialStore for Synthetic {
    fn read(&self, key: &CredentialKey) -> Result<Option<SecretBytes>> {
        assert_eq!(key.kind, CredentialKind::AppPassword);
        self.reads.fetch_add(1, Ordering::SeqCst);
        Ok(Some(SecretBytes::new(
            uuid::Uuid::new_v4().to_string().into_bytes(),
        )?))
    }
    fn write(&self, _: &CredentialKey, _: SecretBytes) -> Result<()> {
        panic!("unexpected credential write")
    }
    fn delete(&self, _: &CredentialKey) -> Result<()> {
        panic!("unexpected credential delete")
    }
}
impl AccessTokens for Synthetic {
    fn access_token(&self, _: &AccountScope, _: Service) -> Result<SecretBytes> {
        self.tokens.fetch_add(1, Ordering::SeqCst);
        SecretBytes::new(uuid::Uuid::new_v4().to_string().into_bytes())
    }
}
fn account(port: u16, tls: TlsMode, auth: MailAuthMethod) -> MailAccount {
    let ep = MailEndpoint {
        host: "127.0.0.1".into(),
        port: port.try_into().unwrap(),
        tls,
        auth,
    };
    MailAccount {
        scope: AccountScope {
            workspace_id: "default".to_string().try_into().unwrap(),
            account_id: MailAccountId::generate(),
        },
        display_name: String::new(),
        address: "fixture@example.invalid".into(),
        created_at_ms: 1,
        connection: MailConnection::Standard {
            imap: ep.clone(),
            smtp: Some(ep),
        },
        oauth: None,
        bridge: None,
    }
}
type Peer = BufReader<StreamOwned<ServerConnection, TcpStream>>;
struct Lab {
    root: Arc<rustls::ClientConfig>,
    socket: TcpListener,
    server: Arc<ServerConfig>,
}
impl Lab {
    fn new(name: &str) -> Self {
        let mut ca = CertificateParams::default();
        ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let ca = CertifiedIssuer::self_signed(ca, KeyPair::generate().unwrap()).unwrap();
        let key = KeyPair::generate().unwrap();
        let cert = CertificateParams::new(vec![name.into()])
            .unwrap()
            .signed_by(&key, &ca)
            .unwrap();
        let server = ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![cert.der().clone()],
            rustls::pki_types::PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
        )
        .unwrap();
        let mut roots = rustls::RootCertStore::empty();
        roots.add(ca.der().clone()).unwrap();
        let socket = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        socket.set_nonblocking(true).unwrap();
        Self {
            root: wire::config(roots).unwrap(),
            socket,
            server: Arc::new(server),
        }
    }
    fn port(&self) -> u16 {
        self.socket.local_addr().unwrap().port()
    }
    fn client<'a>(&self, a: &'a MailAccount, store: &'a Synthetic) -> Client<'a> {
        let mut client = Client::new(a, "local", store, Some(store)).unwrap();
        client.tls = self.root.clone();
        client
    }
    fn accept(&self, upgrade: Option<Service>) -> Peer {
        let start = Instant::now();
        let socket = loop {
            if let Ok((stream, addr)) = self.socket.accept() {
                assert!(addr.ip().is_loopback());
                break stream;
            }
            assert!(
                start.elapsed() < Duration::from_secs(6),
                "fixture accept timed out"
            );
            thread::sleep(Duration::from_millis(5));
        };
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        socket
            .set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut plain = BufReader::new(socket);
        match upgrade {
            Some(Service::Imap) => {
                send(&mut plain, "* OK ready");
                expect(&mut plain, "c CAPABILITY");
                send(&mut plain, "* CAPABILITY IMAP4rev1 STARTTLS\r\nc OK done");
                expect(&mut plain, "t STARTTLS");
                send(&mut plain, "t OK upgrade");
            }
            Some(Service::Submission) => {
                send(&mut plain, "220 ready");
                expect(&mut plain, "EHLO [127.0.0.1]");
                send(&mut plain, "250-local.invalid\r\n250 STARTTLS");
                expect(&mut plain, "STARTTLS");
                send(&mut plain, "220 upgrade");
            }
            None => (),
        }
        assert!(plain.buffer().is_empty());
        BufReader::new(StreamOwned::new(
            ServerConnection::new(self.server.clone()).unwrap(),
            plain.into_inner(),
        ))
    }
}
fn send<S: Read + Write>(r: &mut BufReader<S>, s: &str) {
    write!(r.get_mut(), "{s}\r\n").unwrap();
    r.get_mut().flush().unwrap();
}
fn recv<S: Read>(r: &mut BufReader<S>) -> Zeroizing<String> {
    let mut line = Zeroizing::new(String::new());
    r.take(8192).read_line(&mut line).unwrap();
    assert!(line.ends_with("\r\n"));
    line
}
#[track_caller]
fn expect<S: Read>(r: &mut BufReader<S>, s: &str) {
    assert!(
        recv(r).strip_suffix("\r\n") == Some(s),
        "unexpected command"
    );
}
fn login(peer: &mut Peer, implicit: bool, after: &str, epoch: u32) {
    if implicit {
        send(peer, "* OK ready");
    }
    expect(peer, "c CAPABILITY");
    send(peer, "* CAPABILITY IMAP4rev1 AUTH=PLAIN\r\nc OK done");
    expect(peer, "a AUTHENTICATE PLAIN");
    send(peer, "+ ");
    let frame = recv(peer);
    let decoded = Zeroizing::new(STANDARD.decode(frame.trim()).unwrap());
    assert!(decoded.starts_with(b"\0local\0") && decoded.len() > 7);
    send(peer, "a OK authenticated");
    expect(peer, "c CAPABILITY");
    send(peer, &format!("* CAPABILITY {after}\r\nc OK done"));
    expect(peer, "e EXAMINE \"INBOX\"");
    send(
        peer,
        &format!("* 1 EXISTS\r\n* OK [UIDVALIDITY {epoch}] stable\r\ne OK selected"),
    );
}
fn empty_search(peer: &mut Peer) {
    expect(peer, "s UID SEARCH UID 1:*");
    send(peer, "* SEARCH\r\ns OK done");
}
fn fetched(peer: &mut Peer, uid: u32) {
    expect(
        peer,
        &format!(
            "f UID FETCH {uid} (UID FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS (SUBJECT FROM)])"
        ),
    );
    let fields = "Subject: =?UTF-8?B?5rWL6K+V?=\r\nFrom: fixture@example.invalid\r\n\r\n";
    send(peer,&format!("* 1 FETCH (UID {uid} FLAGS (\\Seen) INTERNALDATE \"21-Dec-2026 10:00:00 +0800\" BODY[HEADER.FIELDS (SUBJECT FROM)] {{{}}}\r\n{fields})\r\nf OK done",fields.len()));
}

#[test]
fn tls_rejects_wrong_name_and_untrusted_chain_before_authentication() {
    for (name, trust) in [("wrong.invalid", true), ("127.0.0.1", false)] {
        let lab = Lab::new(name);
        let store = Synthetic::default();
        let a = account(lab.port(), TlsMode::Implicit, MailAuthMethod::AppPassword);
        let mut client = Client::new(&a, "local", &store, None).unwrap();
        if trust {
            client.tls = lab.root.clone();
        }
        let task = thread::spawn(move || {
            let mut p = lab.accept(None);
            let mut byte = [0];
            assert!(p.read_exact(&mut byte).is_err());
        });
        assert_eq!(client.check_submission(), Err(CertificateMismatch));
        task.join().unwrap();
        assert_eq!(store.reads.load(Ordering::SeqCst), 0);
    }
}
#[test]
fn mandatory_upgrade_and_post_tls_capability_checks() {
    let store = Synthetic::default();
    let server = crate::mail_mock::Server::start(
        "* OK ready\r\n",
        &[(
            "c CAPABILITY\r\n",
            "* CAPABILITY IMAP4rev1 AUTH=PLAIN\r\nc OK done\r\n",
        )],
    );
    let a = account(
        server.addr.port(),
        TlsMode::StartTls,
        MailAuthMethod::AppPassword,
    );
    let client = Client::new(&a, "local", &store, None).unwrap();
    assert_eq!(
        client.mailbox("INBOX").unwrap().probe(),
        Err(InsecureTransport)
    );
    let server = crate::mail_mock::Server::start(
        "220 ready\r\n",
        &[
            (
                "EHLO [127.0.0.1]\r\n",
                "250-local.invalid\r\n250 STARTTLS\r\n",
            ),
            ("STARTTLS\r\n", "454 unavailable\r\n"),
        ],
    );
    let a = account(
        server.addr.port(),
        TlsMode::StartTls,
        MailAuthMethod::AppPassword,
    );
    assert_eq!(
        Client::new(&a, "local", &store, None)
            .unwrap()
            .check_submission(),
        Err(InsecureTransport)
    );
    let lab = Lab::new("127.0.0.1");
    let a = account(lab.port(), TlsMode::StartTls, MailAuthMethod::AppPassword);
    let client = lab.client(&a, &store);
    let task = thread::spawn(move || {
        let mut p = lab.accept(Some(Service::Imap));
        expect(&mut p, "c CAPABILITY");
        send(&mut p, "* CAPABILITY IMAP4rev1\r\nc OK done");
    });
    assert_eq!(
        client.mailbox("INBOX").unwrap().probe(),
        Err(ServerCapabilityMissing)
    );
    task.join().unwrap();
    assert_eq!(store.reads.load(Ordering::SeqCst), 0);
}
#[test]
fn smtp_probe_and_confirmed_self_test_use_separate_sessions() {
    let lab = Lab::new("127.0.0.1");
    let store = Synthetic::default();
    let a = account(lab.port(), TlsMode::StartTls, MailAuthMethod::Oauth);
    let mut client = lab.client(&a, &store);
    let task = thread::spawn(move || {
        for send_message in [false, true] {
            let mut p = lab.accept(Some(Service::Submission));
            expect(&mut p, "EHLO [127.0.0.1]");
            send(&mut p, "250-local.invalid\r\n250 AUTH XOAUTH2");
            assert!(recv(&mut p).starts_with("AUTH XOAUTH2 "));
            send(&mut p, "235 ok");
            if send_message {
                expect(&mut p, "MAIL FROM:<fixture@example.invalid>");
                send(&mut p, "250 ok");
                expect(&mut p, "RCPT TO:<fixture@example.invalid>");
                send(&mut p, "250 ok");
                expect(&mut p, "DATA");
                send(&mut p, "354 proceed");
                expect(&mut p, "From: <fixture@example.invalid>");
                expect(&mut p, "To: <fixture@example.invalid>");
                assert!(recv(&mut p).starts_with("Date: "));
                for line in [
                    "Subject: SocialDeck submission test",
                    "",
                    "SocialDeck SMTP test.",
                    ".",
                ] {
                    expect(&mut p, line);
                }
                send(&mut p, "250 accepted");
            }
            expect(&mut p, "QUIT");
            if !send_message {
                send(&mut p, "221 bye");
            }
        }
    });
    assert!(TestSend::confirm(&a, "other@example.invalid").is_err());
    let mut injected = a.clone();
    injected.address.push_str("\r\nDATA");
    assert!(TestSend::confirm(&injected, &injected.address).is_err());
    let other = account(1, TlsMode::Implicit, MailAuthMethod::Password);
    assert_eq!(
        client.send_test(TestSend::confirm(&other, &other.address).unwrap()),
        Err(InvalidConfiguration)
    );
    client.check_submission().unwrap();
    client
        .send_test(TestSend::confirm(&a, &a.address).unwrap())
        .unwrap();
    task.join().unwrap();
    assert_eq!(store.tokens.load(Ordering::SeqCst), 2);
    assert_eq!(store.reads.load(Ordering::SeqCst), 0);
}
#[test]
fn auth_rejection_never_retries_or_exposes_reply() {
    let lab = Lab::new("127.0.0.1");
    let store = Synthetic::default();
    let a = account(lab.port(), TlsMode::Implicit, MailAuthMethod::AppPassword);
    let client = lab.client(&a, &store);
    let task = thread::spawn(move || {
        let mut p = lab.accept(None);
        send(&mut p, "* OK ready");
        expect(&mut p, "c CAPABILITY");
        send(&mut p, "* CAPABILITY IMAP4rev1 AUTH=PLAIN\r\nc OK done");
        expect(&mut p, "a AUTHENTICATE PLAIN");
        send(&mut p, "+ ");
        drop(recv(&mut p));
        send(&mut p, "a NO private-server-detail");
    });
    let mut index = Index::open(Connection::open_in_memory().unwrap()).unwrap();
    index.register(&a).unwrap();
    let mut runner = Monitor::new(client.mailbox("INBOX").unwrap(), Duration::ZERO);
    let (_tx, rx) = mpsc::channel();
    let err = runner.run(&mut index, &rx, |_| panic!()).unwrap_err();
    assert_eq!(err.to_string(), "authentication_failed");
    assert_eq!(store.reads.load(Ordering::SeqCst), 1);
    task.join().unwrap();
}
#[test]
fn starttls_headers_persist_across_reopen_and_epoch_change_is_explicit() {
    let lab = Lab::new("127.0.0.1");
    let store = Synthetic::default();
    let a = account(lab.port(), TlsMode::StartTls, MailAuthMethod::AppPassword);
    let client = lab.client(&a, &store);
    let task = thread::spawn(move || {
        let mut p = lab.accept(Some(Service::Imap));
        login(&mut p, false, "IMAP4rev1 IDLE", 7);
        expect(&mut p, "s UID SEARCH UID 1:*");
        send(&mut p, "* SEARCH 11 11\r\ns OK done");
        fetched(&mut p, 11);
        expect(&mut p, "i IDLE");
        send(&mut p, "+ idling\r\n* 2 EXISTS");
        expect(&mut p, "DONE");
        send(&mut p, "i OK done");
        expect(&mut p, "s UID SEARCH UID 12:*");
        send(&mut p, "* SEARCH 11\r\ns OK done");
        let mut second = lab.accept(Some(Service::Imap));
        login(&mut second, false, "IMAP4rev1", 8);
    });
    let path = std::env::temp_dir().join(format!("SocialDeck-{}.sqlite3", uuid::Uuid::new_v4()));
    let mut index = Index::open(Connection::open(&path).unwrap()).unwrap();
    index.register(&a).unwrap();
    let mut mailbox = client.mailbox("inbox").unwrap();
    assert!(mailbox.probe().unwrap().idle);
    let batch = mailbox.sync(None, 50).unwrap();
    let m = &batch.messages[0];
    assert_eq!(m.subject.as_deref(), Some("测试"));
    assert!(m.flags.seen);
    assert_eq!(m.remote_id.uid.get(), 11);
    index.commit(None, &batch).unwrap();
    assert_eq!(index.commit(None, &batch), Err(SyncConflict));
    drop(index);
    assert!(mailbox.wait_for_idle(Duration::from_secs(2)).unwrap());
    let mut index = Index::open(Connection::open(&path).unwrap()).unwrap();
    let saved = index.cursor(&a.scope, "INBOX").unwrap().unwrap();
    assert_eq!(saved.last_uid.unwrap().get(), 11);
    assert!(mailbox.sync(Some(&saved), 10).unwrap().messages.is_empty());
    assert!(matches!(
        client.mailbox("INBOX").unwrap().sync(Some(&saved), 10),
        Err(SyncConflict)
    ));
    index.invalidate(&saved).unwrap();
    assert!(index.cursor(&a.scope, "INBOX").unwrap().is_none());
    drop(index);
    task.join().unwrap();
    std::fs::remove_file(path).unwrap();
}
#[test]
fn rev2_search_pages_by_uid_not_sequence_number() {
    let lab = Lab::new("127.0.0.1");
    let store = Synthetic::default();
    let a = account(lab.port(), TlsMode::Implicit, MailAuthMethod::AppPassword);
    let client = lab.client(&a, &store);
    let task = thread::spawn(move || {
        let mut p = lab.accept(None);
        login(&mut p, true, "IMAP4rev2", 7);
        expect(&mut p, "s UID SEARCH RETURN (ALL) UID 1:*");
        send(
            &mut p,
            "* ESEARCH (TAG \"s\") UID ALL 99,11:12\r\ns OK done",
        );
        fetched(&mut p, 11);
    });
    let mut mb = client.mailbox("INBOX").unwrap();
    assert!(client.mailbox("INBOX\r\nX").is_err());
    assert!(mb.sync(None, 101).is_err());
    let page = mb.sync(None, 1).unwrap();
    assert!(page.has_more);
    assert_eq!(page.next_cursor.last_uid.unwrap().get(), 11);
    task.join().unwrap();
}
#[test]
fn idle_disconnect_reconnects_then_falls_back_to_bounded_poll() {
    let lab = Lab::new("127.0.0.1");
    let store = Synthetic::default();
    let a = account(lab.port(), TlsMode::Implicit, MailAuthMethod::AppPassword);
    let client = lab.client(&a, &store);
    let task = thread::spawn(move || {
        let mut p = lab.accept(None);
        login(&mut p, true, "IMAP4rev1 IDLE", 7);
        empty_search(&mut p);
        expect(&mut p, "i IDLE");
        send(&mut p, "+ waiting\r\n* BYE offline");
        drop(p);
        let mut p = lab.accept(None);
        login(&mut p, true, "IMAP4rev1", 7);
        empty_search(&mut p);
    });
    let mut index = Index::open(Connection::open_in_memory().unwrap()).unwrap();
    index.register(&a).unwrap();
    let mut runner = Monitor::new(client.mailbox("INBOX").unwrap(), Duration::ZERO);
    let (tx, rx) = mpsc::channel();
    let mut updates = Vec::new();
    assert_eq!(
        runner.run(&mut index, &rx, |event| {
            updates.push(event);
            if matches!(event, Update::Polling(_)) {
                tx.send(()).unwrap();
            }
        }),
        Err(Cancelled)
    );
    assert_eq!(
        updates[1],
        Update::Reconnecting {
            reason: IdleDisconnected,
            delay: Duration::from_secs(1)
        }
    );
    assert_eq!(updates[3], Update::Polling(Duration::from_secs(30)));
    task.join().unwrap();
}

#[test]
fn quiet_idle_finishes_with_done_and_rejected_idle_disables_it() {
    let lab = Lab::new("127.0.0.1");
    let store = Synthetic::default();
    let a = account(lab.port(), TlsMode::Implicit, MailAuthMethod::AppPassword);
    let client = lab.client(&a, &store);
    let task = thread::spawn(move || {
        let mut p = lab.accept(None);
        login(&mut p, true, "IMAP4rev1 IDLE", 7);
        expect(&mut p, "i IDLE");
        send(&mut p, "+ waiting");
        expect(&mut p, "DONE");
        send(&mut p, "i OK idle complete");
        expect(&mut p, "i IDLE");
        send(&mut p, "i NO unavailable");
        empty_search(&mut p);
    });
    let mut mb = client.mailbox("INBOX").unwrap();
    assert!(!mb.wait_for_idle(Duration::from_millis(80)).unwrap());
    assert!(mb.probe().unwrap().idle);
    assert!(!mb.wait_for_idle(Duration::from_secs(1)).unwrap());
    assert!(!mb.probe().unwrap().idle);
    assert!(mb.sync(None, 10).unwrap().messages.is_empty());
    task.join().unwrap();
}

#[test]
fn bridge_tls_requires_loopback_and_a_sha256_pin() {
    assert!(bridge_tls_config("mail.example.invalid", &"a".repeat(64)).is_err());
    assert!(bridge_tls_config("127.0.0.1", "not-a-fingerprint").is_err());
}

#[test]
fn client_selects_the_pinned_bridge_config_only_for_a_matching_loopback_host() {
    let store = Synthetic::default();
    let mut a = account(993, TlsMode::Implicit, MailAuthMethod::AppPassword);
    let bridge = |host: &str, pin: String| crate::mail_accounts::BridgeConfig {
        host: host.into(),
        certificate_sha256: pin,
    };
    a.bridge = Some(bridge("127.0.0.1", "a".repeat(64)));
    assert!(Client::new(&a, "local", &store, None).is_ok());
    a.bridge = Some(bridge("127.0.0.2", "a".repeat(64)));
    assert_eq!(
        Client::new(&a, "local", &store, None).err(),
        Some(InvalidConfiguration)
    );
    a.bridge = Some(bridge("127.0.0.1", "not-a-pin".into()));
    assert_eq!(
        Client::new(&a, "local", &store, None).err(),
        Some(InvalidConfiguration)
    );
    a.bridge = None;
    assert!(Client::new(&a, "local", &store, None).is_ok());
}

#[test]
fn missing_fetch_and_cross_scope_never_advance_the_index() {
    let lab = Lab::new("127.0.0.1");
    let store = Synthetic::default();
    let a = account(lab.port(), TlsMode::Implicit, MailAuthMethod::AppPassword);
    let client = lab.client(&a, &store);
    let task = thread::spawn(move || {
        let mut p = lab.accept(None);
        login(&mut p, true, "IMAP4rev1", 7);
        expect(&mut p, "s UID SEARCH UID 1:*");
        send(&mut p, "* SEARCH 13\r\ns OK done");
        expect(
            &mut p,
            "f UID FETCH 13 (UID FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS (SUBJECT FROM)])",
        );
        send(&mut p, "f OK gone");
    });
    let mut index = Index::open(Connection::open_in_memory().unwrap()).unwrap();
    index.register(&a).unwrap();
    let mut other = a.clone();
    other.scope.workspace_id = uuid::Uuid::new_v4().to_string().try_into().unwrap();
    assert_eq!(index.verify(&other), Err(SyncConflict));
    let mut runner = Monitor::new(client.mailbox("INBOX").unwrap(), Duration::ZERO);
    assert!(matches!(
        runner.sync_page(&mut index),
        Err(ServerUnavailable)
    ));
    assert!(index.cursor(&a.scope, "INBOX").unwrap().is_none());
    task.join().unwrap();
}

#[test]
fn inconsistent_page_rolls_back_cursor_and_preserves_other_folders() {
    use std::num::NonZeroU32;
    let a = account(1, TlsMode::Implicit, MailAuthMethod::AppPassword);
    let mut index = Index::open(Connection::open_in_memory().unwrap()).unwrap();
    index.register(&a).unwrap();
    let epoch = NonZeroU32::MIN;
    let mut batch = SyncBatch {
        next_cursor: SyncCursor {
            scope: a.scope.clone(),
            folder: "Archive".into(),
            uid_validity: epoch,
            last_uid: None,
        },
        has_more: false,
        messages: vec![],
    };
    index.commit(None, &batch).unwrap();
    batch.next_cursor.folder = "INBOX".into();
    batch.next_cursor.last_uid = Some(epoch);
    batch.messages.push(MailMessage {
        scope: a.scope.clone(),
        remote_id: RemoteMessageId {
            folder: "Archive".into(),
            uid_validity: epoch,
            uid: epoch,
        },
        subject: None,
        sender: None,
        received_at_ms: 1,
        flags: MailFlags::default(),
        notification_state: NotificationState::Pending,
    });
    assert_eq!(index.commit(None, &batch), Err(SyncConflict));
    assert!(index.cursor(&a.scope, "INBOX").unwrap().is_none());
    batch.messages[0].remote_id.folder = "INBOX".into();
    index.commit(None, &batch).unwrap();
    index.invalidate(&batch.next_cursor).unwrap();
    assert!(index.cursor(&a.scope, "Archive").unwrap().is_some());
}

#[test]
fn imap_write_actions_require_read_write_and_matching_uid_validity() {
    use std::num::NonZeroU32;
    let lab = Lab::new("127.0.0.1");
    let store = Synthetic::default();
    let a = account(lab.port(), TlsMode::Implicit, MailAuthMethod::AppPassword);
    let client = lab.client(&a, &store);
    let task = thread::spawn(move || {
        let auth = |p: &mut std::io::BufReader<
            rustls::StreamOwned<rustls::ServerConnection, TcpStream>,
        >,
                    caps: &str| {
            send(p, "* OK ready");
            expect(p, "c CAPABILITY");
            send(p, "* CAPABILITY IMAP4rev1 AUTH=PLAIN\r\nc OK done");
            expect(p, "a AUTHENTICATE PLAIN");
            send(p, "+ ");
            let frame = recv(p);
            let decoded = Zeroizing::new(STANDARD.decode(frame.trim()).unwrap());
            assert!(decoded.starts_with(b"\0local\0") && decoded.len() > 7);
            send(p, "a OK logged in");
            expect(p, "c CAPABILITY");
            send(p, &format!("* CAPABILITY {caps}\r\nc OK done"));
        };
        // 1. probe_writable sees READ-WRITE + MOVE + UIDPLUS
        let mut p = lab.accept(None);
        auth(&mut p, "IMAP4rev1 IDLE MOVE UIDPLUS");
        expect(&mut p, "e SELECT \"INBOX\"");
        send(&mut p, "* OK [UIDVALIDITY 7]\r\ne OK [READ-WRITE] selected");
        expect(&mut p, "q LOGOUT");

        // 2. Star succeeds on matching UIDVALIDITY
        let mut p = lab.accept(None);
        auth(&mut p, "IMAP4rev1 MOVE UIDPLUS");
        expect(&mut p, "e SELECT \"INBOX\"");
        send(&mut p, "* OK [UIDVALIDITY 7]\r\ne OK [READ-WRITE] selected");
        expect(&mut p, "m UID STORE 11 +FLAGS.SILENT (\\Flagged)");
        send(&mut p, "m OK stored");
        expect(&mut p, "q LOGOUT");

        // 3. Move succeeds with MOVE capability
        let mut p = lab.accept(None);
        auth(&mut p, "IMAP4rev1 MOVE UIDPLUS");
        expect(&mut p, "e SELECT \"INBOX\"");
        send(&mut p, "* OK [UIDVALIDITY 7]\r\ne OK [READ-WRITE] selected");
        expect(&mut p, "m UID MOVE 11 \"Archive\"");
        send(&mut p, "m OK moved");
        expect(&mut p, "q LOGOUT");

        // 4. UIDVALIDITY mismatch rejects delete before any STORE
        let mut p = lab.accept(None);
        auth(&mut p, "IMAP4rev1 MOVE UIDPLUS");
        expect(&mut p, "e SELECT \"INBOX\"");
        send(
            &mut p,
            "* OK [UIDVALIDITY 99]\r\ne OK [READ-WRITE] selected",
        );
        expect(&mut p, "q LOGOUT");

        // 5. READ-ONLY mailbox rejects write
        let mut p = lab.accept(None);
        auth(&mut p, "IMAP4rev1 MOVE UIDPLUS");
        expect(&mut p, "e SELECT \"INBOX\"");
        send(&mut p, "* OK [UIDVALIDITY 7]\r\ne OK [READ-ONLY] selected");
        expect(&mut p, "q LOGOUT");
    });

    let mb = client.mailbox("INBOX").unwrap();
    let caps = mb.probe_writable().unwrap();
    assert!(
        caps.star
            && caps.mark_read
            && caps.move_messages
            && caps.archive_messages
            && caps.delete_messages
    );
    let remote = RemoteMessageId {
        folder: "INBOX".into(),
        uid_validity: NonZeroU32::new(7).unwrap(),
        uid: NonZeroU32::new(11).unwrap(),
    };
    mb.apply_action(&remote, MailMessageAction::Star, None)
        .unwrap();
    mb.apply_action(&remote, MailMessageAction::MoveMessages, Some("Archive"))
        .unwrap();
    assert_eq!(
        mb.apply_action(&remote, MailMessageAction::DeleteMessages, None),
        Err(SyncConflict)
    );
    assert_eq!(
        mb.apply_action(&remote, MailMessageAction::Star, None),
        Err(ServerCapabilityMissing)
    );
    task.join().unwrap();
}

#[test]
fn list_folders_decodes_utf7_and_prioritizes_inbox_and_special_use() {
    let lab = Lab::new("127.0.0.1");
    let store = Synthetic::default();
    let a = account(lab.port(), TlsMode::Implicit, MailAuthMethod::AppPassword);
    let client = lab.client(&a, &store);
    let task = thread::spawn(move || {
        let mut p = lab.accept(None);
        send(&mut p, "* OK ready");
        expect(&mut p, "c CAPABILITY");
        send(&mut p, "* CAPABILITY IMAP4rev1 AUTH=PLAIN\r\nc OK done");
        expect(&mut p, "a AUTHENTICATE PLAIN");
        send(&mut p, "+ ");
        let frame = recv(&mut p);
        let decoded = Zeroizing::new(STANDARD.decode(frame.trim()).unwrap());
        assert!(decoded.starts_with(b"\0local\0") && decoded.len() > 7);
        send(&mut p, "a OK logged in");
        expect(&mut p, "c CAPABILITY");
        send(&mut p, "* CAPABILITY IMAP4rev1 SPECIAL-USE\r\nc OK done");
        expect(&mut p, "l LIST \"\" \"*\"");
        send(
            &mut p,
            concat!(
                "* LIST (\\HasNoChildren) \"/\" \"Work/&U,BTFw-\"\r\n",
                "* LIST (\\Trash) \"/\" \"Trash\"\r\n",
                "* LIST (\\Sent) \"/\" \"Sent\"\r\n",
                "* LIST (\\Noselect) \"/\" \"[Gmail]\"\r\n",
                "* LIST (\\HasNoChildren) \"/\" \"INBOX\"\r\n",
                "l OK list done"
            ),
        );
        expect(&mut p, "q LOGOUT");
    });
    let folders = client.list_folders().unwrap();
    assert_eq!(folders.len(), 5);
    assert_eq!(folders[0].name, "INBOX");
    assert_eq!(folders[1].name, "Sent");
    assert_eq!(folders[1].special_use.as_deref(), Some("sent"));
    assert_eq!(folders[2].name, "Trash");
    assert_eq!(folders[2].special_use.as_deref(), Some("trash"));
    assert!(folders
        .iter()
        .any(|f| f.name == "Work/台北" && f.selectable));
    assert!(folders.iter().any(|f| f.name == "[Gmail]" && !f.selectable));
    task.join().unwrap();
}

#[test]
fn fetch_body_sanitizes_html_blocks_remote_images_and_enforces_size_limit() {
    use std::num::NonZeroU32;
    let lab = Lab::new("127.0.0.1");
    let store = Synthetic::default();
    let a = account(lab.port(), TlsMode::Implicit, MailAuthMethod::AppPassword);
    let client = lab.client(&a, &store);
    let raw_mime = concat!(
        "Subject: Synthetic Report\r\n",
        "From: sender@example.invalid\r\n",
        "MIME-Version: 1.0\r\n",
        "Content-Type: multipart/alternative; boundary=\"b1\"\r\n\r\n",
        "--b1\r\n",
        "Content-Type: text/plain; charset=utf-8\r\n\r\n",
        "Plain text body.\r\n",
        "--b1\r\n",
        "Content-Type: text/html; charset=utf-8\r\n\r\n",
        "<div><script>alert(1)</script><p onclick=\"bad()\">Hi</p>",
        "<img src=\"https://tracker.invalid/px.png\">",
        "<a href=\"https://example.org/ok\">Link</a></div>\r\n",
        "--b1--\r\n"
    );
    let raw_len = raw_mime.len();
    let task = thread::spawn(move || {
        let mut p = lab.accept(None);
        login(&mut p, true, "IMAP4rev1", 7);
        // 1. Default fetch (remote images blocked)
        expect(&mut p, "s UID FETCH 11 (UID RFC822.SIZE INTERNALDATE)");
        send(
            &mut p,
            &format!(
                "* 1 FETCH (UID 11 RFC822.SIZE {raw_len} INTERNALDATE \"01-Jan-2026 00:00:00 +0000\")\r\ns OK done"
            ),
        );
        expect(&mut p, "b UID FETCH 11 (UID INTERNALDATE BODY.PEEK[])");
        send(
            &mut p,
            &format!("* 1 FETCH (UID 11 BODY[] {{{raw_len}}}\r\n{raw_mime})\r\nb OK done"),
        );
        // 2. Opt-in remote image fetch
        expect(&mut p, "s UID FETCH 11 (UID RFC822.SIZE INTERNALDATE)");
        send(
            &mut p,
            &format!(
                "* 1 FETCH (UID 11 RFC822.SIZE {raw_len} INTERNALDATE \"01-Jan-2026 00:00:00 +0000\")\r\ns OK done"
            ),
        );
        expect(&mut p, "b UID FETCH 11 (UID INTERNALDATE BODY.PEEK[])");
        send(
            &mut p,
            &format!("* 1 FETCH (UID 11 BODY[] {{{raw_len}}}\r\n{raw_mime})\r\nb OK done"),
        );
        // 3. Oversized RFC822.SIZE rejected before downloading body
        expect(&mut p, "s UID FETCH 12 (UID RFC822.SIZE INTERNALDATE)");
        let too_big = MAX_MAIL_BODY_BYTES + 1;
        send(
            &mut p,
            &format!(
                "* 2 FETCH (UID 12 RFC822.SIZE {too_big} INTERNALDATE \"01-Jan-2026 00:00:00 +0000\")\r\ns OK done"
            ),
        );
    });

    let mut mb = client.mailbox("INBOX").unwrap();
    let id = RemoteMessageId {
        folder: "INBOX".into(),
        uid_validity: NonZeroU32::new(7).unwrap(),
        uid: NonZeroU32::new(11).unwrap(),
    };
    let body = mb.fetch_body(&id, false).unwrap();
    assert_eq!(body.subject.as_deref(), Some("Synthetic Report"));
    assert_eq!(body.text.as_deref(), Some("Plain text body."));
    let html = body.sanitized_html.as_deref().unwrap();
    assert!(!html.contains("script"));
    assert!(!html.contains("onclick"));
    assert!(!html.contains("tracker.invalid"));
    assert!(html.contains("href=\"https://example.org/ok\""));
    assert_eq!(body.blocked_remote_images, 1);
    assert!(!body.remote_images_allowed);

    let allowed = mb.fetch_body(&id, true).unwrap();
    assert_eq!(allowed.blocked_remote_images, 0);
    assert!(allowed.remote_images_allowed);
    assert!(allowed
        .sanitized_html
        .as_deref()
        .unwrap()
        .contains("https://tracker.invalid/px.png"));

    // Oversized message rejected before BODY.PEEK[]
    let big = RemoteMessageId {
        folder: "INBOX".into(),
        uid_validity: NonZeroU32::new(7).unwrap(),
        uid: NonZeroU32::new(12).unwrap(),
    };
    assert_eq!(mb.fetch_body(&big, false), Err(OperationFailed));

    // Folder mismatch rejected locally without issuing any BODY fetch
    let stale = RemoteMessageId {
        folder: "Other".into(),
        uid_validity: NonZeroU32::new(9).unwrap(),
        uid: NonZeroU32::new(11).unwrap(),
    };
    assert_eq!(mb.fetch_body(&stale, false), Err(SyncConflict));
    task.join().unwrap();
}

#[test]
fn index_lists_messages_by_folder_and_updates_local_actions() {
    use std::num::NonZeroU32;
    let a = account(993, TlsMode::Implicit, MailAuthMethod::AppPassword);
    let mut index = Index::open(Connection::open_in_memory().unwrap()).unwrap();
    index.register(&a).unwrap();
    let epoch = NonZeroU32::new(7).unwrap();
    let msg1 = MailMessage {
        scope: a.scope.clone(),
        remote_id: RemoteMessageId {
            folder: "INBOX".into(),
            uid_validity: epoch,
            uid: NonZeroU32::new(1).unwrap(),
        },
        subject: Some("First".into()),
        sender: Some("a@example.invalid".into()),
        received_at_ms: 1000,
        flags: MailFlags::default(),
        notification_state: NotificationState::Pending,
    };
    let msg2 = MailMessage {
        scope: a.scope.clone(),
        remote_id: RemoteMessageId {
            folder: "INBOX".into(),
            uid_validity: epoch,
            uid: NonZeroU32::new(2).unwrap(),
        },
        subject: Some("Second".into()),
        sender: Some("b@example.invalid".into()),
        received_at_ms: 2000,
        flags: MailFlags::default(),
        notification_state: NotificationState::Pending,
    };
    let batch = SyncBatch {
        messages: vec![msg1.clone(), msg2.clone()],
        next_cursor: SyncCursor {
            scope: a.scope.clone(),
            folder: "INBOX".into(),
            uid_validity: epoch,
            last_uid: Some(NonZeroU32::new(2).unwrap()),
        },
        has_more: false,
    };
    index.commit_batch(None, &batch).unwrap();
    let page = index.list_messages(&a.scope, "INBOX", 1, 0).unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].subject.as_deref(), Some("Second"));
    let page2 = index.list_messages(&a.scope, "INBOX", 1, 1).unwrap();
    assert_eq!(page2.len(), 1);
    assert_eq!(page2[0].subject.as_deref(), Some("First"));
    index
        .apply_local_action(&a.scope, &msg2.remote_id, MailMessageAction::MarkRead)
        .unwrap();
    index
        .apply_local_action(&a.scope, &msg2.remote_id, MailMessageAction::Star)
        .unwrap();
    let updated = index.list_messages(&a.scope, "INBOX", 2, 0).unwrap();
    assert!(updated[0].flags.seen && updated[0].flags.flagged);
    index
        .apply_local_action(&a.scope, &msg2.remote_id, MailMessageAction::DeleteMessages)
        .unwrap();
    let remaining = index.list_messages(&a.scope, "INBOX", 10, 0).unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].subject.as_deref(), Some("First"));
}
