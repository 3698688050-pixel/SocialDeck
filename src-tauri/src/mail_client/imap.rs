use super::*;
use imap_proto::{AttributeValue as Attr, MailboxDatum, NameAttribute, Response};
use mailparse::{DispositionType, MailHeaderMap, ParsedMail};
use std::{collections::BTreeSet, num::NonZeroU32, time::Instant};

pub struct Imap<'a> {
    pub(super) client: &'a Client<'a>,
    pub(super) folder: String,
    session: Option<Session>,
}
struct Session {
    wire: Wire,
    caps: MailCapabilities,
    epoch: NonZeroU32,
    rev2: bool,
}
const MAX_RESPONSE: usize = 4 * 1024 * 1024;
const MAX_PAGE: usize = 100;
const MAX_FOLDERS: usize = 256;
const MAX_TEXT_BYTES: usize = 512 * 1024;
const MAX_MIME_DEPTH: usize = 16;

fn text(line: &[u8]) -> Result<&str> {
    std::str::from_utf8(line)
        .map(str::trim_end)
        .map_err(|_| OperationFailed)
}
fn tagged(line: &str, tag: &str) -> Result<bool> {
    let mut fields = line.split_ascii_whitespace();
    match (fields.next(), fields.next()) {
        (Some("*"), Some(s)) if s.eq_ignore_ascii_case("BYE") => Err(ServerUnavailable),
        (Some("*"), Some(_)) => Ok(false),
        (Some(t), Some(s)) if t == tag && s.eq_ignore_ascii_case("OK") => Ok(true),
        _ => Err(OperationFailed),
    }
}
/// Consume each literal as bytes; a tag-looking line inside a header is never a completion.
fn command(w: &mut Wire, request: &str) -> Result<Vec<Vec<u8>>> {
    command_with_limit(w, request, 65536, MAX_RESPONSE)
}
fn command_with_limit(
    w: &mut Wire,
    request: &str,
    max_literal: usize,
    max_response: usize,
) -> Result<Vec<Vec<u8>>> {
    w.send(request)?;
    let tag = request
        .split_ascii_whitespace()
        .next()
        .ok_or(InvalidConfiguration)?;
    let mut rows = Vec::new();
    let mut remaining = max_response;
    for _ in 0..1024 {
        let mut row = w.line(remaining)?;
        if tagged(text(&row)?, tag)? {
            return Ok(rows);
        }
        if tag != "e" && validity_notice(text(&row)?) {
            return Err(SyncConflict);
        }
        let accepts_literal = row
            .split(|c| *c == b' ')
            .nth(2)
            .is_some_and(|v| v.eq_ignore_ascii_case(b"FETCH"))
            || row
                .split(|c| *c == b' ')
                .nth(1)
                .is_some_and(|v| v.eq_ignore_ascii_case(b"LIST"));
        if accepts_literal {
            for _ in 0..8 {
                if !row.ends_with(b"}\r\n") {
                    break;
                }
                let pos = row
                    .iter()
                    .rposition(|c| *c == b'{')
                    .ok_or(OperationFailed)?;
                let len: usize = text(&row[pos + 1..row.len() - 3])?
                    .parse()
                    .map_err(|_| OperationFailed)?;
                let cap = max_literal.min(remaining.saturating_sub(row.len()));
                row.extend(w.literal_up_to(len, cap)?);
                row.extend(w.line(16384)?);
            }
        }
        remaining = remaining.checked_sub(row.len()).ok_or(OperationFailed)?;
        rows.push(row);
    }
    Err(OperationFailed)
}
fn capabilities(w: &mut Wire) -> Result<BTreeSet<String>> {
    let mut set = BTreeSet::new();
    for row in command(w, "c CAPABILITY")? {
        let row = text(&row)?.to_ascii_uppercase();
        if let Some(list) = row.strip_prefix("* CAPABILITY ") {
            set.extend(list.split_ascii_whitespace().map(String::from));
        }
    }
    if !set.contains("IMAP4REV1") && !set.contains("IMAP4REV2") {
        return Err(ServerCapabilityMissing);
    }
    Ok(set)
}
fn validity_notice(line: &str) -> bool {
    let prefix = "* OK [UIDVALIDITY ";
    line.get(..prefix.len())
        .is_some_and(|part| part.eq_ignore_ascii_case(prefix))
}

// RFC 3501 modified UTF-7 uses UTF-16BE for runs outside printable ASCII.
fn legacy_folder(folder: &str) -> String {
    let mut result = String::new();
    let mut encoded = Vec::new();
    let flush = |encoded: &mut Vec<u8>, result: &mut String| {
        if !encoded.is_empty() {
            result.push('&');
            result.push_str(
                &base64::engine::general_purpose::STANDARD_NO_PAD
                    .encode(&*encoded)
                    .replace('/', ","),
            );
            result.push('-');
            encoded.clear();
        }
    };
    for unit in folder.encode_utf16() {
        if (32..=126).contains(&unit) {
            flush(&mut encoded, &mut result);
            result.push(unit as u8 as char);
            if unit == 38 {
                result.push('-');
            }
        } else {
            encoded.extend_from_slice(&unit.to_be_bytes());
        }
    }
    flush(&mut encoded, &mut result);
    result
}

/// Decodes RFC 3501 modified UTF-7 mailbox names back into UTF-8.
fn decode_legacy_folder(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'&' {
            let ch = raw[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let Some(end_rel) = bytes[i + 1..].iter().position(|&b| b == b'-') else {
            out.push('&');
            i += 1;
            continue;
        };
        let section = &raw[i + 1..i + 1 + end_rel];
        i += end_rel + 2;
        if section.is_empty() {
            out.push('&');
            continue;
        }
        let standard = section.replace(',', "/");
        if let Ok(decoded) = base64::engine::general_purpose::STANDARD_NO_PAD.decode(&standard) {
            if decoded.len().is_multiple_of(2) {
                let units: Vec<u16> = decoded
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| u16::from_be_bytes(*pair))
                    .collect();
                if let Ok(text) = String::from_utf16(&units) {
                    out.push_str(&text);
                    continue;
                }
            }
        }
        out.push('&');
        out.push_str(section);
        out.push('-');
    }
    out
}

fn folder_sort_key(folder: &MailFolder) -> (u8, String) {
    let rank = if folder.name.eq_ignore_ascii_case("INBOX") {
        0
    } else {
        match folder.special_use.as_deref() {
            Some("sent") => 1,
            Some("drafts") => 2,
            Some("archive") => 3,
            Some("flagged") => 4,
            Some("junk") => 5,
            Some("trash") => 6,
            Some("all") => 7,
            _ => 8,
        }
    };
    (rank, folder.name.to_ascii_lowercase())
}

fn parse_list_folder(row: &[u8], rev2: bool) -> Option<MailFolder> {
    let (
        [],
        Response::MailboxData(MailboxDatum::List {
            name_attributes,
            delimiter,
            name,
        }),
    ) = Response::from_bytes(row).ok()?
    else {
        return None;
    };
    let mut selectable = true;
    let mut special_use = None;
    for attr in name_attributes {
        match attr {
            NameAttribute::NoSelect => selectable = false,
            NameAttribute::Sent => special_use = Some("sent".to_owned()),
            NameAttribute::Drafts => special_use = Some("drafts".to_owned()),
            NameAttribute::Archive => special_use = Some("archive".to_owned()),
            NameAttribute::Trash => special_use = Some("trash".to_owned()),
            NameAttribute::Junk => special_use = Some("junk".to_owned()),
            NameAttribute::Flagged => special_use = Some("flagged".to_owned()),
            NameAttribute::All => special_use = Some("all".to_owned()),
            _ => {}
        }
    }
    let decoded = if rev2 {
        name.into_owned()
    } else {
        decode_legacy_folder(&name)
    };
    if decoded.is_empty() || decoded.len() > 1024 || decoded.chars().any(char::is_control) {
        return None;
    }
    let normalized = if decoded.eq_ignore_ascii_case("INBOX") {
        "INBOX".to_owned()
    } else {
        decoded
    };
    Some(MailFolder {
        name: normalized,
        delimiter: delimiter.map(|d| d.into_owned()),
        special_use,
        selectable,
    })
}

impl Client<'_> {
    /// Lists server folders prioritizing INBOX and standard special-use mailboxes.
    pub fn list_folders(&self) -> Result<Vec<MailFolder>> {
        let (mut w, _after, rev2) = authenticate(self)?;
        let rows = command(&mut w, "l LIST \"\" \"*\"")?;
        let _ = w.send("q LOGOUT");
        let mut seen = BTreeSet::new();
        let mut folders = Vec::new();
        for row in rows {
            if folders.len() >= MAX_FOLDERS {
                break;
            }
            if let Some(folder) = parse_list_folder(&row, rev2) {
                if seen.insert(folder.name.clone()) {
                    folders.push(folder);
                }
            }
        }
        folders.sort_by_key(folder_sort_key);
        Ok(folders)
    }
}
fn examine(w: &mut Wire, folder: &str) -> Result<NonZeroU32> {
    let mut epoch = None;
    let quoted = folder.replace('\\', "\\\\").replace('"', "\\\"");
    for row in command(w, &format!("e EXAMINE \"{quoted}\""))? {
        let line = text(&row)?.to_ascii_uppercase();
        if let Some(s) = line.strip_prefix("* OK [UIDVALIDITY ") {
            let value = s
                .split_once(']')
                .ok_or(OperationFailed)?
                .0
                .parse::<NonZeroU32>()
                .map_err(|_| OperationFailed)?;
            if epoch.replace(value).is_some() {
                return Err(SyncConflict);
            }
        }
    }
    epoch.ok_or(SyncConflict)
}
fn select_writable(w: &mut Wire, folder: &str) -> Result<(NonZeroU32, bool)> {
    let mut epoch = None;
    let quoted = folder.replace('\\', "\\\\").replace('"', "\\\"");
    w.send(&format!("e SELECT \"{quoted}\""))?;
    let mut remaining = MAX_RESPONSE;
    for _ in 0..1024 {
        let row = w.line(remaining)?;
        let line = text(&row)?;
        let upper = line.to_ascii_uppercase();
        if upper.starts_with("E OK") {
            let read_write = upper.contains("[READ-WRITE]");
            return epoch.map(|e| (e, read_write)).ok_or(SyncConflict);
        }
        if upper.starts_with("E NO") || upper.starts_with("E BAD") {
            return Err(OperationFailed);
        }
        if upper.starts_with("* BYE") {
            return Err(ServerUnavailable);
        }
        if let Some(s) = upper.strip_prefix("* OK [UIDVALIDITY ") {
            let value = s
                .split_once(']')
                .ok_or(OperationFailed)?
                .0
                .parse::<NonZeroU32>()
                .map_err(|_| OperationFailed)?;
            if epoch.replace(value).is_some() {
                return Err(SyncConflict);
            }
        }
        remaining = remaining.checked_sub(row.len()).ok_or(OperationFailed)?;
    }
    Err(OperationFailed)
}
fn authenticate(client: &Client<'_>) -> Result<(Wire, BTreeSet<String>, bool)> {
    let ep = client.endpoint(Service::Imap)?;
    let mut w = Wire::connect(ep, client.tls.clone())?;
    if !w.text()?.to_ascii_uppercase().starts_with("* OK ") {
        return Err(ServerUnavailable);
    }
    if ep.tls == TlsMode::StartTls {
        if !capabilities(&mut w)?.contains("STARTTLS") {
            return Err(InsecureTransport);
        }
        command(&mut w, "t STARTTLS").map_err(|_| InsecureTransport)?;
        w = w.upgrade(ep, client.tls.clone())?;
    }
    w.secure()?;
    let before = capabilities(&mut w)?;
    let mechanism = client.mechanism(Service::Imap)?;
    if !before.contains(&format!("AUTH={mechanism}")) {
        return Err(ServerCapabilityMissing);
    }
    w.send(&format!("a AUTHENTICATE {mechanism}"))?;
    let challenge = w.text()?;
    if challenge != "+" && challenge != "+ " {
        return Err(AuthenticationFailed);
    }
    w.send(&client.sasl(Service::Imap)?)?;
    for n in 0..32 {
        let line = w.text()?;
        if tagged(&line, "a").map_err(|_| AuthenticationFailed)? {
            break;
        }
        if n == 31 {
            return Err(AuthenticationFailed);
        }
    }
    let after = capabilities(&mut w)?;
    let rev2 = after.contains("IMAP4REV2");
    if rev2 && after.contains("IMAP4REV1") {
        command(&mut w, "r ENABLE IMAP4rev2")?;
    }
    Ok((w, after, rev2))
}
impl Session {
    fn open(client: &Client<'_>, folder: &str) -> Result<Self> {
        let (mut w, after, rev2) = authenticate(client)?;
        let name = if rev2 {
            folder.to_owned()
        } else {
            legacy_folder(folder)
        };
        let epoch = examine(&mut w, &name)?;
        // EXAMINE is read-only. Do not infer write rights from MOVE or UIDPLUS.
        let caps = MailCapabilities {
            read: true,
            incremental_sync: true,
            idle: rev2 || after.contains("IDLE"),
            ..Default::default()
        };
        Ok(Self {
            wire: w,
            caps,
            epoch,
            rev2,
        })
    }
    fn page(
        &mut self,
        scope: &AccountScope,
        folder: &str,
        cursor: Option<&SyncCursor>,
        limit: usize,
    ) -> Result<SyncBatch> {
        if cursor.is_some_and(|c| c.uid_validity != self.epoch) {
            return Err(SyncConflict);
        }
        let after = cursor.and_then(|c| c.last_uid);
        let mut ids = BTreeSet::new();
        if let Some(low) = after.map_or(0, NonZeroU32::get).checked_add(1) {
            let options = if self.rev2 { " RETURN (ALL)" } else { "" };
            let mut found = false;
            for row in command(
                &mut self.wire,
                &format!("s UID SEARCH{options} UID {low}:*"),
            )? {
                let line = text(&row)?;
                let mut words = line.split_ascii_whitespace().skip(1);
                match words.next().map(str::to_ascii_uppercase).as_deref() {
                    Some("SEARCH") => {
                        found = true;
                        for word in words {
                            let id = word.parse::<NonZeroU32>().map_err(|_| OperationFailed)?;
                            // n:* can include the final older UID even when n is above it.
                            if id.get() >= low {
                                ids.insert(id);
                                if ids.len() > limit + 1 {
                                    ids.pop_last();
                                }
                            }
                        }
                    }
                    Some("ESEARCH") => {
                        found = true;
                        if !words.any(|s| s.eq_ignore_ascii_case("UID")) {
                            return Err(OperationFailed);
                        }
                        if words.any(|s| s.eq_ignore_ascii_case("ALL")) {
                            let set = words.next().ok_or(OperationFailed)?;
                            for (i, part) in set.split(',').enumerate() {
                                if i >= 100_000 {
                                    return Err(OperationFailed);
                                }
                                let (a, b) = part.split_once(':').unwrap_or((part, part));
                                let a = a.parse::<NonZeroU32>().map_err(|_| OperationFailed)?.get();
                                let b = b.parse::<NonZeroU32>().map_err(|_| OperationFailed)?.get();
                                for uid in (a.min(b).max(low)..=a.max(b)).take(limit + 1) {
                                    ids.insert(NonZeroU32::new(uid).ok_or(OperationFailed)?);
                                    if ids.len() > limit + 1 {
                                        ids.pop_last();
                                    }
                                }
                            }
                        }
                    }
                    _ => (),
                }
            }
            if !found {
                return Err(OperationFailed);
            }
        }
        let has_more = ids.len() > limit;
        if has_more {
            ids.pop_last();
        }
        let mut messages = Vec::new();
        if !ids.is_empty() {
            let set = ids
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let request=format!("f UID FETCH {set} (UID FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS (SUBJECT FROM)])");
            for row in command(&mut self.wire, &request)? {
                if !row
                    .split(|c| *c == b' ')
                    .nth(2)
                    .is_some_and(|v| v.eq_ignore_ascii_case(b"FETCH"))
                {
                    continue;
                }
                if let Some(message) = header(&row, scope, folder, self.epoch)? {
                    if ids.remove(&message.remote_id.uid) {
                        messages.push(message);
                    }
                }
            }
            // Never advance past a truncated response. Re-search on a fresh connection.
            if !ids.is_empty() {
                return Err(ServerUnavailable);
            }
            messages.sort_by_key(|m| m.remote_id.uid);
        }
        let last_uid = messages.last().map(|m| m.remote_id.uid).or(after);
        Ok(SyncBatch {
            messages,
            has_more,
            next_cursor: SyncCursor {
                scope: scope.clone(),
                folder: folder.to_owned(),
                uid_validity: self.epoch,
                last_uid,
            },
        })
    }
    fn idle(&mut self, timeout: Duration) -> Result<bool> {
        if !self.caps.idle {
            return Ok(false);
        }
        self.wire.send("i IDLE")?;
        let mut changed = false;
        for n in 0..32 {
            let row = self.wire.text()?;
            if row.starts_with('+') {
                break;
            }
            if row.to_ascii_uppercase().starts_with("I NO ")
                || row.to_ascii_uppercase().starts_with("I BAD ")
            {
                self.caps.idle = false;
                return Ok(false);
            }
            if !row.starts_with("* ") || row.to_ascii_uppercase().starts_with("* BYE") || n == 31 {
                return Err(IdleDisconnected);
            }
            changed |= is_update(&row)?;
        }
        let end = Instant::now() + timeout.min(Duration::from_secs(25 * 60));
        for _ in 0..128 {
            if changed {
                break;
            }
            let Some(left) = end
                .checked_duration_since(Instant::now())
                .filter(|t| !t.is_zero())
            else {
                break;
            };
            let Some(row) = self.wire.idle_line(left)? else {
                break;
            };
            let row = text(&row)?;
            if !row.starts_with("* ") || row.to_ascii_uppercase().starts_with("* BYE") {
                return Err(IdleDisconnected);
            }
            changed = is_update(row)?;
        }
        self.wire.send("DONE")?;
        for _ in 0..128 {
            let row = self.wire.text()?;
            if tagged(&row, "i")? {
                return Ok(changed);
            }
            changed |= is_update(&row)?;
        }
        Err(IdleDisconnected)
    }
}
fn is_update(row: &str) -> Result<bool> {
    if validity_notice(row) {
        return Err(SyncConflict);
    }
    Ok(row.split_ascii_whitespace().any(|v| {
        matches!(
            v.to_ascii_uppercase().as_str(),
            "EXISTS" | "EXPUNGE" | "FETCH"
        )
    }))
}
fn header(
    row: &[u8],
    scope: &AccountScope,
    folder: &str,
    epoch: NonZeroU32,
) -> Result<Option<MailMessage>> {
    let ([], Response::Fetch(_, attrs)) = Response::from_bytes(row).map_err(|_| OperationFailed)?
    else {
        return Err(OperationFailed);
    };
    let mut uid = None;
    let mut time = None;
    let mut flags = None;
    let mut fields = None;
    for attr in attrs {
        match attr {
            Attr::Uid(id) => uid = NonZeroU32::new(id),
            Attr::InternalDate(date) => {
                time = chrono::DateTime::parse_from_str(date.trim(), "%e-%b-%Y %H:%M:%S %z")
                    .ok()
                    .map(|t| t.timestamp_millis())
            }
            Attr::Flags(list) => {
                let has = |name: &str| list.iter().any(|s| s.eq_ignore_ascii_case(name));
                flags = Some(MailFlags {
                    seen: has("\\Seen"),
                    flagged: has("\\Flagged"),
                    answered: has("\\Answered"),
                    deleted: has("\\Deleted"),
                });
            }
            Attr::BodySection {
                data: Some(data), ..
            } => {
                let (headers, _) = mailparse::parse_headers(&data).map_err(|_| OperationFailed)?;
                fields = Some((
                    headers.get_first_value("Subject"),
                    headers.get_first_value("From"),
                ));
            }
            _ => (),
        }
    }
    let Some((subject, sender)) = fields else {
        return Ok(None);
    };
    Ok(Some(MailMessage {
        scope: scope.clone(),
        remote_id: RemoteMessageId {
            folder: folder.into(),
            uid_validity: epoch,
            uid: uid.ok_or(OperationFailed)?,
        },
        subject,
        sender,
        received_at_ms: time.ok_or(OperationFailed)?,
        flags: flags.ok_or(OperationFailed)?,
        notification_state: NotificationState::Pending,
    }))
}
fn extract_mime_bodies(
    part: &ParsedMail<'_>,
    depth: usize,
    plain: &mut Option<String>,
    html: &mut Option<String>,
) {
    if depth > MAX_MIME_DEPTH {
        return;
    }
    if part.get_content_disposition().disposition == DispositionType::Attachment {
        return;
    }
    if part.subparts.is_empty() {
        let mime = part.ctype.mimetype.to_ascii_lowercase();
        if mime == "text/plain" && plain.is_none() {
            if let Ok(body) = part.get_body() {
                *plain = Some(body);
            }
        } else if mime == "text/html" && html.is_none() {
            if let Ok(body) = part.get_body() {
                *html = Some(body);
            }
        }
        return;
    }
    for sub in &part.subparts {
        extract_mime_bodies(sub, depth + 1, plain, html);
    }
}

fn truncate_utf8(mut value: String, max_bytes: usize) -> (String, bool) {
    if value.len() <= max_bytes {
        return (value, false);
    }
    let mut cut = max_bytes;
    while cut > 0 && !value.is_char_boundary(cut) {
        cut -= 1;
    }
    value.truncate(cut);
    (value, true)
}

impl Session {
    fn fetch_body(
        &mut self,
        scope: &AccountScope,
        remote_id: &RemoteMessageId,
        allow_remote_images: bool,
    ) -> Result<MailBody> {
        if remote_id.uid_validity != self.epoch {
            return Err(SyncConflict);
        }
        let uid = remote_id.uid.get();
        let size_rows = command(
            &mut self.wire,
            &format!("s UID FETCH {uid} (UID RFC822.SIZE INTERNALDATE)"),
        )?;
        let mut declared_size: Option<usize> = None;
        let mut received_at_ms: Option<i64> = None;
        for row in size_rows {
            if !row
                .split(|c| *c == b' ')
                .nth(2)
                .is_some_and(|v| v.eq_ignore_ascii_case(b"FETCH"))
            {
                continue;
            }
            let ([], Response::Fetch(_, attrs)) =
                Response::from_bytes(&row).map_err(|_| OperationFailed)?
            else {
                continue;
            };
            let mut matched_uid = false;
            for attr in attrs {
                match attr {
                    Attr::Uid(id) if id == uid => matched_uid = true,
                    Attr::Rfc822Size(sz) => declared_size = Some(sz as usize),
                    Attr::InternalDate(date) => {
                        received_at_ms =
                            chrono::DateTime::parse_from_str(date.trim(), "%e-%b-%Y %H:%M:%S %z")
                                .ok()
                                .map(|t| t.timestamp_millis());
                    }
                    _ => {}
                }
            }
            if matched_uid && declared_size.is_some_and(|sz| sz > MAX_MAIL_BODY_BYTES) {
                return Err(OperationFailed);
            }
        }
        let rows = command_with_limit(
            &mut self.wire,
            &format!("b UID FETCH {uid} (UID INTERNALDATE BODY.PEEK[])"),
            MAX_MAIL_BODY_BYTES,
            MAX_MAIL_BODY_BYTES + 65536,
        )?;
        let mut raw_body: Option<Vec<u8>> = None;
        for row in rows {
            if !row
                .split(|c| *c == b' ')
                .nth(2)
                .is_some_and(|v| v.eq_ignore_ascii_case(b"FETCH"))
            {
                continue;
            }
            let ([], Response::Fetch(_, attrs)) =
                Response::from_bytes(&row).map_err(|_| OperationFailed)?
            else {
                continue;
            };
            let mut matched_uid = false;
            let mut bytes = None;
            for attr in attrs {
                match attr {
                    Attr::Uid(id) if id == uid => matched_uid = true,
                    Attr::InternalDate(date) if received_at_ms.is_none() => {
                        received_at_ms =
                            chrono::DateTime::parse_from_str(date.trim(), "%e-%b-%Y %H:%M:%S %z")
                                .ok()
                                .map(|t| t.timestamp_millis());
                    }
                    Attr::BodySection {
                        data: Some(data), ..
                    } => {
                        bytes = Some(data.into_owned());
                    }
                    _ => {}
                }
            }
            if matched_uid && bytes.is_some() {
                raw_body = bytes;
                break;
            }
        }
        let raw = raw_body.ok_or(OperationFailed)?;
        let raw_bytes = raw.len();
        if raw_bytes > MAX_MAIL_BODY_BYTES {
            return Err(OperationFailed);
        }
        let parsed = mailparse::parse_mail(&raw).map_err(|_| OperationFailed)?;
        let subject = parsed.headers.get_first_value("Subject");
        let sender = parsed.headers.get_first_value("From");
        let mut plain = None;
        let mut html = None;
        extract_mime_bodies(&parsed, 0, &mut plain, &mut html);
        let mut truncated = false;
        let text = plain.map(|t| {
            let (cut, was_cut) = truncate_utf8(t, MAX_TEXT_BYTES);
            truncated |= was_cut;
            cut
        });
        let mut blocked_remote_images = 0usize;
        let sanitized_html = html.map(|h| {
            let clean = sanitize::sanitize_html(&h, allow_remote_images);
            blocked_remote_images = clean.blocked_remote_images;
            truncated |= clean.truncated;
            clean.html
        });
        Ok(MailBody {
            scope: scope.clone(),
            remote_id: remote_id.clone(),
            subject,
            sender,
            received_at_ms: received_at_ms.unwrap_or(0),
            text,
            sanitized_html,
            blocked_remote_images,
            remote_images_allowed: allow_remote_images,
            truncated,
            raw_bytes,
        })
    }
}

impl<'a> Imap<'a> {
    pub(super) fn new(client: &'a Client<'a>, folder: &str) -> Result<Self> {
        if folder.is_empty() || folder.len() > 1024 || folder.chars().any(char::is_control) {
            return Err(InvalidConfiguration);
        }
        let folder = if folder.eq_ignore_ascii_case("INBOX") {
            "INBOX"
        } else {
            folder
        };
        Ok(Self {
            client,
            folder: folder.to_owned(),
            session: None,
        })
    }
    fn session(&mut self) -> Result<&mut Session> {
        if self.session.is_none() {
            self.session = Some(Session::open(self.client, &self.folder)?);
        }
        self.session.as_mut().ok_or(ServerUnavailable)
    }
    pub(super) fn disconnect(&mut self) {
        self.session = None;
    }
    /// Fetches one message body on demand with a hard byte ceiling and strict HTML sanitization.
    /// Never persists body content to disk or SQLite.
    pub fn fetch_body(
        &mut self,
        remote_id: &RemoteMessageId,
        allow_remote_images: bool,
    ) -> Result<MailBody> {
        if remote_id.folder != self.folder {
            return Err(SyncConflict);
        }
        let scope = self.client.account.scope.clone();
        let result = self
            .session()?
            .fetch_body(&scope, remote_id, allow_remote_images);
        if result.is_err() {
            self.disconnect();
        }
        result
    }

    /// Probes actual folder write access via SELECT [READ-WRITE] and declared IMAP extensions.
    pub fn probe_writable(&self) -> Result<MailCapabilities> {
        let (mut w, after, rev2) = authenticate(self.client)?;
        let name = if rev2 {
            self.folder.clone()
        } else {
            legacy_folder(&self.folder)
        };
        let (_, writable) = select_writable(&mut w, &name)?;
        let _ = w.send("q LOGOUT");
        let has_move = writable && (rev2 || after.contains("MOVE"));
        let has_expunge = writable && (rev2 || after.contains("UIDPLUS"));
        Ok(MailCapabilities {
            read: true,
            incremental_sync: true,
            idle: rev2 || after.contains("IDLE"),
            mark_read: writable,
            star: writable,
            move_messages: has_move,
            archive_messages: has_move,
            delete_messages: has_expunge,
            smtp_submission: false,
        })
    }
    /// Executes a verified, UIDVALIDITY-checked remote mutation via SELECT [READ-WRITE].
    pub fn apply_action(
        &self,
        remote_id: &RemoteMessageId,
        action: MailMessageAction,
        target_folder: Option<&str>,
    ) -> Result<()> {
        if remote_id.folder != self.folder {
            return Err(SyncConflict);
        }
        if let Some(target) = target_folder {
            if target.is_empty() || target.len() > 1024 || target.chars().any(char::is_control) {
                return Err(InvalidConfiguration);
            }
        }
        let archive_target =
            if action == MailMessageAction::ArchiveMessages && target_folder.is_none() {
                self.client
                    .list_folders()?
                    .into_iter()
                    .find(|folder| {
                        folder.selectable
                            && (folder.special_use.as_deref() == Some("archive")
                                || folder.special_use.as_deref() == Some("all")
                                || folder.name.eq_ignore_ascii_case("Archive"))
                    })
                    .map(|folder| folder.name)
            } else {
                None
            };
        let (mut w, after, rev2) = authenticate(self.client)?;
        let encode = |f: &str| {
            let raw = if rev2 { f.to_owned() } else { legacy_folder(f) };
            raw.replace('\\', "\\\\").replace('"', "\\\"")
        };
        let name = if rev2 {
            self.folder.clone()
        } else {
            legacy_folder(&self.folder)
        };
        let (epoch, writable) = select_writable(&mut w, &name)?;
        if epoch != remote_id.uid_validity {
            let _ = w.send("q LOGOUT");
            return Err(SyncConflict);
        }
        if !writable {
            let _ = w.send("q LOGOUT");
            return Err(ServerCapabilityMissing);
        }
        let uid = remote_id.uid.get();
        let result = match action {
            MailMessageAction::MarkRead => {
                command(&mut w, &format!("m UID STORE {uid} +FLAGS.SILENT (\\Seen)")).map(|_| ())
            }
            MailMessageAction::MarkUnread => {
                command(&mut w, &format!("m UID STORE {uid} -FLAGS.SILENT (\\Seen)")).map(|_| ())
            }
            MailMessageAction::Star => command(
                &mut w,
                &format!("m UID STORE {uid} +FLAGS.SILENT (\\Flagged)"),
            )
            .map(|_| ()),
            MailMessageAction::Unstar => command(
                &mut w,
                &format!("m UID STORE {uid} -FLAGS.SILENT (\\Flagged)"),
            )
            .map(|_| ()),
            MailMessageAction::MoveMessages | MailMessageAction::ArchiveMessages => {
                if !rev2 && !after.contains("MOVE") {
                    Err(ServerCapabilityMissing)
                } else {
                    let dest = match action {
                        MailMessageAction::ArchiveMessages => target_folder
                            .or(archive_target.as_deref())
                            .ok_or(ServerCapabilityMissing)?,
                        _ => target_folder.ok_or(InvalidConfiguration)?,
                    };
                    let quoted = encode(dest);
                    command(&mut w, &format!("m UID MOVE {uid} \"{quoted}\"")).map(|_| ())
                }
            }
            MailMessageAction::DeleteMessages => {
                if !rev2 && !after.contains("UIDPLUS") {
                    Err(ServerCapabilityMissing)
                } else {
                    command(
                        &mut w,
                        &format!("m UID STORE {uid} +FLAGS.SILENT (\\Deleted)"),
                    )?;
                    command(&mut w, &format!("x UID EXPUNGE {uid}")).map(|_| ())
                }
            }
        };
        let _ = w.send("q LOGOUT");
        result
    }
}
impl MailConnector for Imap<'_> {
    fn probe(&mut self) -> Result<MailCapabilities> {
        Ok(self.session()?.caps)
    }
    fn sync(&mut self, cursor: Option<&SyncCursor>, limit: usize) -> Result<SyncBatch> {
        if !(1..=MAX_PAGE).contains(&limit) {
            return Err(InvalidConfiguration);
        }
        let scope = &self.client.account.scope;
        if cursor.is_some_and(|c| &c.scope != scope || c.folder != self.folder) {
            return Err(SyncConflict);
        }
        let folder = self.folder.clone();
        let result = self.session()?.page(scope, &folder, cursor, limit);
        if result.is_err() {
            self.disconnect();
        }
        result
    }
    fn wait_for_idle(&mut self, timeout: Duration) -> Result<bool> {
        match self.session()?.idle(timeout) {
            Ok(changed) => Ok(changed),
            Err(error) => {
                self.disconnect();
                Err(if error == SyncConflict {
                    SyncConflict
                } else {
                    IdleDisconnected
                })
            }
        }
    }
}

#[test]
fn mailbox_encoding_preserves_local_names() {
    let encoded = legacy_folder("A&B/台北/日本語");
    assert_eq!(encoded, "A&-B/&U,BTFw-/&ZeVnLIqe-");
    assert_eq!(decode_legacy_folder(&encoded), "A&B/台北/日本語");
    assert_eq!(
        is_update("* OK [UIDVALIDITY 42] changed"),
        Err(SyncConflict)
    );
}
