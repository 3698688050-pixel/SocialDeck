//! SRV results are untrusted proposals. Discovery never connects or looks up credentials.
use super::*;
use std::{net::IpAddr, num::NonZeroU16, ptr};
use windows_sys::Win32::{
    Foundation::{DNS_ERROR_RCODE_NAME_ERROR, DNS_INFO_NO_RECORDS},
    NetworkManagement::Dns::*,
};

pub(crate) fn validate_host(host: &str) -> Result<()> {
    if host.parse::<IpAddr>().is_ok() {
        return Ok(());
    }
    if host.len() > 253
        || host.split('.').any(|s| {
            s.is_empty()
                || s.len() > 63
                || s.starts_with('-')
                || s.ends_with('-')
                || !s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    {
        return Err(InvalidConfiguration);
    }
    Ok(())
}

struct Record {
    priority: u16,
    weight: u16,
    host: String,
    port: u16,
}
fn query(name: &str) -> Result<Vec<Record>> {
    let name: Vec<_> = name.encode_utf16().chain([0]).collect();
    let mut raw = ptr::null_mut();
    // SAFETY: DnsQuery_W writes one Windows-owned, wide-character record list.
    // windows-sys declares the output as DNS_RECORDA even for the W function.
    let status = unsafe {
        DnsQuery_W(
            name.as_ptr(),
            DNS_TYPE_SRV,
            DNS_QUERY_TREAT_AS_FQDN,
            ptr::null_mut(),
            &mut raw,
            ptr::null_mut(),
        )
    };
    if status == DNS_ERROR_RCODE_NAME_ERROR || status == DNS_INFO_NO_RECORDS as u32 {
        return Ok(Vec::new());
    }
    if status != 0 {
        return Err(ServerUnavailable);
    }
    let mut records = Vec::new();
    // SAFETY: inspect only SRV union members and copy terminated names before freeing the list.
    unsafe {
        let mut next = raw.cast::<DNS_RECORDW>();
        while let Some(record) = next.as_ref() {
            next = record.pNext;
            if record.wType != DNS_TYPE_SRV {
                continue;
            }
            let srv = record.Data.SRV;
            if srv.pNameTarget.is_null() {
                continue;
            }
            let host = windows_core::PCWSTR(srv.pNameTarget)
                .to_string()
                .unwrap_or_default();
            records.push(Record {
                priority: srv.wPriority,
                weight: srv.wWeight,
                host,
                port: srv.wPort,
            });
        }
        if !raw.is_null() {
            DnsFree(raw.cast(), DnsFreeRecordList);
        }
    }
    Ok(records)
}

/// RFC 6186 / 8314. Return candidates for native review, including cross-domain targets.
/// An empty list means manual configuration. Do not guess hosts or downgrade TLS.
pub fn discover(domain: &str, service: Service, auth: MailAuthMethod) -> Result<Vec<MailEndpoint>> {
    candidates(domain, service, auth, query)
}
fn candidates(
    domain: &str,
    service: Service,
    auth: MailAuthMethod,
    lookup: impl Fn(&str) -> Result<Vec<Record>>,
) -> Result<Vec<MailEndpoint>> {
    validate_host(domain)?;
    if !domain.contains('.') || domain.parse::<IpAddr>().is_ok() {
        return Err(InvalidConfiguration);
    }
    let labels = match service {
        Service::Imap => ["imaps", "imap"],
        Service::Submission => ["submissions", "submission"],
    };
    let mut endpoints = Vec::new();
    for (label, tls) in labels
        .into_iter()
        .zip([TlsMode::Implicit, TlsMode::StartTls])
    {
        let mut records = lookup(&format!("_{label}._tcp.{domain}."))?;
        if records.iter().any(|r| r.host == ".") {
            continue;
        }
        records.sort_by_key(|r| r.priority);
        while !records.is_empty() && endpoints.len() < 16 {
            let n = records.partition_point(|r| r.priority == records[0].priority);
            let sum: u64 = records[..n].iter().map(|r| u64::from(r.weight)).sum();
            let random = uuid::Uuid::new_v4().as_u128() as u64;
            let chosen = if sum == 0 {
                random as usize % n
            } else {
                let mut draw = random % sum;
                records[..n]
                    .iter()
                    .position(|r| {
                        if draw < u64::from(r.weight) {
                            true
                        } else {
                            draw -= u64::from(r.weight);
                            false
                        }
                    })
                    .ok_or(InvalidConfiguration)?
            };
            let record = records.remove(chosen);
            let host = record
                .host
                .strip_suffix('.')
                .unwrap_or(&record.host)
                .to_ascii_lowercase();
            validate_host(&host)?;
            if host.parse::<IpAddr>().is_ok() {
                return Err(InvalidConfiguration);
            }
            endpoints.push(MailEndpoint {
                host,
                port: NonZeroU16::new(record.port).ok_or(InvalidConfiguration)?,
                tls,
                auth,
            });
        }
    }
    Ok(endpoints)
}

#[test]
fn srv_is_ordered_and_never_guesses_plaintext() {
    let proposal = candidates(
        "example.invalid",
        Service::Imap,
        MailAuthMethod::Oauth,
        |q| {
            let row = |priority, port| Record {
                priority,
                weight: 1,
                host: "srv.invalid.".into(),
                port,
            };
            Ok(match q {
                "_imaps._tcp.example.invalid." => vec![row(10, 1993), row(0, 993)],
                "_imap._tcp.example.invalid." => vec![row(0, 143)],
                _ => panic!(),
            })
        },
    )
    .unwrap();
    assert_eq!(
        proposal.iter().map(|e| e.port.get()).collect::<Vec<_>>(),
        [993, 1993, 143]
    );
    assert_eq!(proposal[2].tls, TlsMode::StartTls);
    assert!(candidates(
        "example.invalid",
        Service::Submission,
        MailAuthMethod::Password,
        |_| Ok(vec![Record {
            priority: 0,
            weight: 0,
            host: ".".into(),
            port: 0
        }])
    )
    .unwrap()
    .is_empty());
    assert!(candidates(
        "user@example.invalid",
        Service::Imap,
        MailAuthMethod::Oauth,
        |_| panic!()
    )
    .is_err());
}
