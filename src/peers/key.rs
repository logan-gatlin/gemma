use super::pace::Paces;
use crate::editor::memory;
use quinn::{
    ClientConfig, Connection, ServerConfig, TransportConfig,
    crypto::rustls::{QuicClientConfig, QuicServerConfig},
};
use rustls::{
    DigitallySignedStruct, DistinguishedName, Error, SignatureScheme,
    client::{
        AlwaysResolvesClientRawPublicKeys,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    },
    crypto::{CryptoProvider, ring, verify_tls13_signature_with_raw_key},
    pki_types::{
        CertificateDer, PrivatePkcs8KeyDer, ServerName, SubjectPublicKeyInfoDer, UnixTime,
    },
    server::{
        AlwaysResolvesServerRawPublicKeys,
        danger::{ClientCertVerified, ClientCertVerifier},
    },
    sign::CertifiedKey,
    version::TLS13,
};
use serde::{Deserialize, Serialize};
use std::{
    fmt, fs, io,
    io::Write as _,
    sync::{Arc, OnceLock},
    time::Duration,
};

const PUBLIC: [u8; 12] = [0x30, 0x2a, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 3, 0x21, 0];
const PRIVATE: [u8; 16] = [
    0x30, 0x2e, 2, 1, 0, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 4, 0x22, 4, 0x20,
];
const ALIVE: Duration = Duration::from_millis(500);
const LOST: Duration = Duration::from_secs(3);
const WINDOW: u32 = 64 << 20;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Key(pub [u8; 32]);

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl From<Key> for String {
    fn from(key: Key) -> Self {
        key.to_string()
    }
}

impl TryFrom<String> for Key {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let mut key = [0; 32];
        if text.len() != 64 || !text.is_ascii() {
            return Err("not a key");
        }
        for (i, byte) in key.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).map_err(|_| "not a key")?;
        }
        Ok(Self(key))
    }
}

impl Key {
    fn read(spki: &[u8]) -> Option<Self> {
        let key = spki.strip_prefix(&PUBLIC)?;
        Some(Self(key.try_into().ok()?))
    }

    pub fn of(connection: &Connection) -> Option<Self> {
        let shown = connection.peer_identity()?;
        Self::read(shown.downcast::<Vec<CertificateDer>>().ok()?.first()?)
    }
}

pub struct Own {
    pub key: Key,
    certified: Arc<CertifiedKey>,
}

#[expect(deprecated)]
fn provider() -> CryptoProvider {
    ring::default_provider()
}

pub fn random() -> [u8; 32] {
    let mut bytes = [0; 32];
    let filled = provider().secure_random.fill(&mut bytes);
    filled.expect("random numbers from the system");
    bytes
}

fn seed() -> io::Result<[u8; 32]> {
    let file = memory("key").ok_or(io::ErrorKind::NotFound)?;
    if let Ok(seed) = fs::read(&file) {
        return seed
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidData.into());
    }
    let folder = file.parent().unwrap_or(&file);
    fs::create_dir_all(folder)?;
    let (seed, mut fresh) = (random(), tempfile::NamedTempFile::new_in(folder)?);
    fresh.write_all(&seed)?;
    match fresh.persist_noclobber(&file) {
        Ok(_) => Ok(seed),
        Err(_) => fs::read(&file)?
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidData.into()),
    }
}

impl Own {
    pub fn get() -> Result<&'static Self, String> {
        static OWN: OnceLock<Result<Own, String>> = OnceLock::new();
        let own = OWN.get_or_init(|| {
            super::ferry::number()?;
            let seed = seed().map_err(|error| format!("Gemma has no key of its own. {error}"))?;
            Self::from(seed).ok_or_else(|| "The key of this Gemma is broken.".into())
        });
        own.as_ref().map_err(Clone::clone)
    }

    pub fn from(seed: [u8; 32]) -> Option<Self> {
        let private = PrivatePkcs8KeyDer::from([&PRIVATE[..], &seed].concat());
        let signs = ring::sign::any_eddsa_type(&private).ok()?;
        let public = signs.public_key()?.to_vec();
        Some(Self {
            key: Key::read(&public)?,
            certified: Arc::new(CertifiedKey::new(vec![public.into()], signs)),
        })
    }

    pub fn calls(&self, other: Option<Key>) -> Result<ClientConfig, Error> {
        let verifier = Arc::new(Meets(other));
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(provider()))
            .with_protocol_versions(&[&TLS13])?
            .dangerous()
            .with_custom_certificate_verifier(verifier)
            .with_client_cert_resolver(Arc::new(AlwaysResolvesClientRawPublicKeys::new(
                self.certified.clone(),
            )));
        let config = QuicClientConfig::try_from(config);
        let config = config.map_err(|error| Error::General(error.to_string()))?;
        let mut config = ClientConfig::new(Arc::new(config));
        config.transport_config(transport(other.is_some()));
        Ok(config)
    }

    pub fn answers(&self) -> Result<ServerConfig, Error> {
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(provider()))
            .with_protocol_versions(&[&TLS13])?
            .with_client_cert_verifier(Arc::new(Meets(None)))
            .with_cert_resolver(Arc::new(AlwaysResolvesServerRawPublicKeys::new(
                self.certified.clone(),
            )));
        let config = QuicServerConfig::try_from(config);
        let config = config.map_err(|error| Error::General(error.to_string()))?;
        let mut config = ServerConfig::with_crypto(Arc::new(config));
        config
            .transport_config(transport(false))
            .max_incoming(8)
            .incoming_buffer_size(16384)
            .incoming_buffer_size_total(65536);
        Ok(config)
    }
}

pub fn confirmed(line: &Connection) {
    line.set_max_concurrent_bi_streams(2u32.into());
    line.set_receive_window((2 * WINDOW).into());
    line.set_max_concurrent_uni_streams(24u32.into());
}

fn transport(confirmed: bool) -> Arc<TransportConfig> {
    let mut transport = TransportConfig::default();
    transport
        .congestion_controller_factory(Arc::new(Paces))
        .stream_receive_window(WINDOW.into())
        .max_concurrent_bidi_streams(1u32.into())
        .max_concurrent_uni_streams(if confirmed { 24u32 } else { 0u32 }.into())
        .datagram_receive_buffer_size(Some(4096))
        .receive_window(if confirmed { 2 * WINDOW } else { 16384 }.into())
        .send_window(2 * u64::from(WINDOW))
        .keep_alive_interval(Some(ALIVE))
        .max_idle_timeout(LOST.try_into().ok());
    Arc::new(transport)
}

#[derive(Debug)]
struct Meets(Option<Key>);

impl Meets {
    fn knows(&self, shown: &CertificateDer<'_>) -> Result<(), Error> {
        let key = Key::read(shown).ok_or(Error::NoCertificatesPresented)?;
        match self.0.is_none_or(|wanted| wanted == key) {
            true => Ok(()),
            false => Err(Error::General(OTHER.into())),
        }
    }
}

pub const OTHER: &str = "another key";

fn signed(
    message: &[u8],
    shown: &CertificateDer<'_>,
    signature: &DigitallySignedStruct,
) -> Result<HandshakeSignatureValid, Error> {
    let key = SubjectPublicKeyInfoDer::from(shown.as_ref());
    let ways = provider().signature_verification_algorithms;
    verify_tls13_signature_with_raw_key(message, &key, signature, &ways)
}

fn never() -> Result<HandshakeSignatureValid, Error> {
    Err(Error::General("only TLS 1.3".into()))
}

impl ServerCertVerifier for Meets {
    fn verify_server_cert(
        &self,
        shown: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        self.knows(shown).map(|()| ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        never()
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        shown: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        signed(message, shown, signature)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED25519]
    }

    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}

impl ClientCertVerifier for Meets {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        shown: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        self.knows(shown).map(|()| ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        never()
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        shown: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        signed(message, shown, signature)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED25519]
    }

    fn requires_raw_public_keys(&self) -> bool {
        true
    }
}
