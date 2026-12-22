use super::*;

/// No default approval. A consumed request permits one fixed self-test, never a retry.
pub struct TestSend {
    scope: AccountScope,
    recipient: String,
}
impl TestSend {
    pub fn confirm(account: &MailAccount, entered_address: &str) -> Result<Self> {
        let (local, domain) = entered_address
            .split_once('@')
            .ok_or(InvalidConfiguration)?;
        if entered_address != account.address
            || entered_address.len() > 254
            || local.is_empty()
            || local.len() > 64
            || local.starts_with('.')
            || local.ends_with('.')
            || local.contains("..")
            || !local
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".+_-".contains(&c))
        {
            return Err(InvalidConfiguration);
        }
        discovery::validate_host(domain)?;
        Ok(Self {
            scope: account.scope.clone(),
            recipient: entered_address.into(),
        })
    }
}
fn reply(w: &mut Wire, expected: u16) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    for _ in 0..64 {
        let row = w.text()?;
        let code = row
            .get(..3)
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or(OperationFailed)?;
        if code != expected {
            return Err(match code {
                421 => ServerUnavailable,
                530 | 534 | 535 | 334 => AuthenticationFailed,
                _ => OperationFailed,
            });
        }
        let more = match row.as_bytes().get(3) {
            Some(b'-') => true,
            None | Some(b' ') => false,
            _ => return Err(OperationFailed),
        };
        lines.push(row.get(4..).unwrap_or_default().to_ascii_uppercase());
        if !more {
            return Ok(lines);
        }
    }
    Err(OperationFailed)
}
fn ehlo(w: &mut Wire) -> Result<Vec<String>> {
    w.send("EHLO [127.0.0.1]")?;
    Ok(reply(w, 250)?.into_iter().skip(1).collect())
}
impl Client<'_> {
    fn submission(&self) -> Result<Wire> {
        let service = Service::Submission;
        let ep = self.endpoint(service)?;
        let mut w = Wire::connect(ep, self.tls.clone())?;
        reply(&mut w, 220)?;
        if ep.tls == TlsMode::StartTls {
            if !ehlo(&mut w)?.iter().any(|s| s == "STARTTLS") {
                return Err(InsecureTransport);
            }
            w.send("STARTTLS")?;
            reply(&mut w, 220).map_err(|_| InsecureTransport)?;
            w = w.upgrade(ep, self.tls.clone())?;
        }
        w.secure()?;
        let mechanism = self.mechanism(service)?;
        if !ehlo(&mut w)?
            .iter()
            .filter_map(|s| s.strip_prefix("AUTH "))
            .any(|v| v.split_ascii_whitespace().any(|m| m == mechanism))
        {
            return Err(ServerCapabilityMissing);
        }
        let data = self.sasl(service)?;
        let line = Zeroizing::new(format!("AUTH {mechanism} {}", data.as_str()));
        w.send(&line)?;
        reply(&mut w, 235)?;
        Ok(w)
    }
    pub fn send_test(&self, approval: TestSend) -> Result<()> {
        if approval.scope != self.account.scope || approval.recipient != self.account.address {
            return Err(InvalidConfiguration);
        }
        let address = approval.recipient;
        let mut w = self.submission()?;
        w.send(&format!("MAIL FROM:<{address}>"))?;
        reply(&mut w, 250)?;
        w.send(&format!("RCPT TO:<{address}>"))?;
        reply(&mut w, 250)?;
        w.send("DATA")?;
        reply(&mut w, 354)?;
        for line in [
            format!("From: <{address}>"),
            format!("To: <{address}>"),
            format!(
                "Date: {}",
                chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now()).to_rfc2822()
            ),
        ] {
            w.send(&line)?;
        }
        for line in [
            "Subject: SocialDeck submission test",
            "",
            "SocialDeck SMTP test.",
            ".",
        ] {
            w.send(line)?;
        }
        reply(&mut w, 250)?;
        // Acceptance is final even if QUIT fails. Lost acknowledgements are never retried.
        let _ = w.send("QUIT");
        Ok(())
    }
}
impl SubmissionProbe for Client<'_> {
    fn check_submission(&mut self) -> Result<()> {
        let mut w = self.submission()?;
        w.send("QUIT")?;
        reply(&mut w, 221)?;
        Ok(())
    }
}
