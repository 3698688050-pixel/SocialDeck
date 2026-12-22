use super::*;
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    pki_types::{CertificateDer, ServerName, UnixTime},
    ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore, SignatureScheme,
    StreamOwned,
};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpStream, ToSocketAddrs},
};

pub(super) fn config(roots: RootCertStore) -> Result<Arc<ClientConfig>> {
    let config = ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|_| InsecureTransport)?
    .with_root_certificates(roots)
    .with_no_client_auth();
    Ok(Arc::new(config))
}

#[derive(Debug)]
struct PinnedVerifier {
    inner: Arc<dyn ServerCertVerifier>,
    pin: [u8; 32],
}

impl ServerCertVerifier for PinnedVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        // This verifier is only reachable through bridge_tls_config(), which
        // rejects every non-loopback host before building the config. The
        // explicitly supplied leaf fingerprint is the trust anchor for that
        // loopback bridge; still require a matching TLS handshake signature.
        let _ = (intermediates, server_name, ocsp_response, now);
        let digest = crate::mail_accounts::sha256(end_entity.as_ref());
        if digest != self.pin {
            return Err(rustls::Error::General("certificate pin mismatch".into()));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

pub(super) fn config_with_pin(roots: RootCertStore, pin_hex: &str) -> Result<Arc<ClientConfig>> {
    let pin = parse_pin(pin_hex)?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let verifier = rustls::client::WebPkiServerVerifier::builder_with_provider(
        Arc::new(roots),
        provider.clone(),
    )
    .build()
    .map_err(|_| InsecureTransport)?;
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| InsecureTransport)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PinnedVerifier {
            inner: verifier,
            pin,
        }))
        .with_no_client_auth();
    Ok(Arc::new(config))
}

fn parse_pin(value: &str) -> Result<[u8; 32]> {
    let value = value.trim();
    if value.len() != 64 {
        return Err(InvalidConfiguration);
    }
    let mut out = [0u8; 32];
    for (index, pair) in value.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let high = (pair[0] as char).to_digit(16).ok_or(InvalidConfiguration)?;
        let low = (pair[1] as char).to_digit(16).ok_or(InvalidConfiguration)?;
        out[index] = ((high << 4) | low) as u8;
    }
    Ok(out)
}

enum Transport {
    Plain(TcpStream),
    Secure(Box<StreamOwned<ClientConnection, TcpStream>>),
}
impl Read for Transport {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Secure(s) => s.read(buf),
        }
    }
}
pub(super) struct Wire(BufReader<Transport>);
impl Wire {
    pub fn connect(endpoint: &MailEndpoint, tls: Arc<ClientConfig>) -> Result<Self> {
        let mut addresses = (endpoint.host.as_str(), endpoint.port.get())
            .to_socket_addrs()
            .map_err(|_| ServerUnavailable)?;
        let socket = addresses
            .by_ref()
            .take(4)
            .find_map(|addr| TcpStream::connect_timeout(&addr, Duration::from_secs(5)).ok())
            .ok_or(ServerUnavailable)?;
        socket
            .set_read_timeout(Some(IO_TIMEOUT))
            .map_err(|_| ServerUnavailable)?;
        socket
            .set_write_timeout(Some(IO_TIMEOUT))
            .map_err(|_| ServerUnavailable)?;
        let wire = Self(BufReader::new(Transport::Plain(socket)));
        if endpoint.tls == TlsMode::Implicit {
            wire.upgrade(endpoint, tls)
        } else {
            Ok(wire)
        }
    }
    pub fn upgrade(self, endpoint: &MailEndpoint, tls: Arc<ClientConfig>) -> Result<Self> {
        if !self.0.buffer().is_empty() {
            return Err(InsecureTransport);
        }
        let Transport::Plain(mut socket) = self.0.into_inner() else {
            return Err(InsecureTransport);
        };
        let name = ServerName::try_from(endpoint.host.clone()).map_err(|_| InvalidConfiguration)?;
        let mut conn = ClientConnection::new(tls, name).map_err(|_| InsecureTransport)?;
        while conn.is_handshaking() {
            conn.complete_io(&mut socket).map_err(|e| {
                match e.get_ref().and_then(|e| e.downcast_ref::<rustls::Error>()) {
                    Some(rustls::Error::InvalidCertificate(_)) => CertificateMismatch,
                    _ => InsecureTransport,
                }
            })?;
        }
        Ok(Self(BufReader::new(Transport::Secure(Box::new(
            StreamOwned::new(conn, socket),
        )))))
    }
    pub fn secure(&self) -> Result<()> {
        if matches!(self.0.get_ref(), Transport::Secure(_)) {
            Ok(())
        } else {
            Err(InsecureTransport)
        }
    }
    pub fn send(&mut self, line: &str) -> Result<()> {
        if line.contains(['\r', '\n', '\0']) {
            return Err(InvalidConfiguration);
        }
        let writer: &mut dyn Write = match self.0.get_mut() {
            Transport::Plain(s) => s,
            Transport::Secure(s) => s.as_mut(),
        };
        writer
            .write_all(line.as_bytes())
            .and_then(|_| writer.write_all(b"\r\n"))
            .and_then(|_| writer.flush())
            .map_err(|_| ServerUnavailable)
    }
    fn read_timeout(&self, timeout: Duration) -> Result<()> {
        let Transport::Secure(s) = self.0.get_ref() else {
            return Err(InsecureTransport);
        };
        // Set SO_RCVTIMEO on the actual Windows receive handle, not a duplicate.
        s.sock
            .set_read_timeout(Some(timeout))
            .map_err(|_| ServerUnavailable)
    }
    /// Only a timeout before any byte of an IDLE notification counts as a quiet mailbox.
    pub fn idle_line(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>> {
        self.read_timeout(timeout)?;
        let result = self.read_line(8192, true);
        self.read_timeout(IO_TIMEOUT)?;
        result
    }
    fn read_line(&mut self, max: usize, idle: bool) -> Result<Option<Vec<u8>>> {
        let mut bytes = Vec::new();
        match (&mut self.0).take(max as u64).read_until(b'\n', &mut bytes) {
            Err(e)
                if idle
                    && bytes.is_empty()
                    && matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
            {
                return Ok(None)
            }
            Err(_) | Ok(0) => return Err(ServerUnavailable),
            Ok(_) => (),
        }
        if !bytes.ends_with(b"\r\n") {
            return Err(OperationFailed);
        }
        Ok(Some(bytes))
    }
    pub fn line(&mut self, max: usize) -> Result<Vec<u8>> {
        self.read_line(max, false)?.ok_or(ServerUnavailable)
    }
    pub fn text(&mut self) -> Result<String> {
        let mut bytes = self.line(16384)?;
        bytes.truncate(bytes.len() - 2);
        String::from_utf8(bytes).map_err(|_| OperationFailed)
    }
    pub fn literal(&mut self, size: usize) -> Result<Vec<u8>> {
        self.literal_up_to(size, 65536)
    }
    pub fn literal_up_to(&mut self, size: usize, max: usize) -> Result<Vec<u8>> {
        if size > max {
            return Err(OperationFailed);
        }
        let mut bytes = vec![0; size];
        self.0
            .read_exact(&mut bytes)
            .map_err(|_| ServerUnavailable)?;
        Ok(bytes)
    }
}
