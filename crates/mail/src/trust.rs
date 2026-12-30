use std::sync::Arc;

use rustls::ClientConfig;
use rustls::crypto::CryptoProvider;
use rustls_platform_verifier::BuilderVerifierExt;

use crate::mailbox::Failure;

/// Which certificates of a mail server the app accepts.
#[derive(Clone)]
pub struct Trust(pub(crate) Arc<ClientConfig>);

impl Trust {
    /// Those that the operating system accepts.
    pub fn system() -> Result<Self, Failure> {
        let broken = |error: rustls::Error| Failure::Unreachable(error.to_string());
        let config = ClientConfig::builder_with_provider(ring())
            .with_safe_default_protocol_versions()
            .and_then(BuilderVerifierExt::with_platform_verifier)
            .map_err(broken)?;
        Ok(Self(Arc::new(config.with_no_client_auth())))
    }

    /// Only those of 1 authority, for a mail server of a test.
    #[cfg(feature = "test-seams")]
    pub fn only(authority: &[u8]) -> Result<Self, Failure> {
        let broken = |error: rustls::Error| Failure::Unreachable(error.to_string());
        let mut roots = rustls::RootCertStore::empty();
        roots.add(authority.to_vec().into()).map_err(broken)?;
        let config = ClientConfig::builder_with_provider(ring())
            .with_safe_default_protocol_versions()
            .map_err(broken)?;
        Ok(Self(Arc::new(
            config.with_root_certificates(roots).with_no_client_auth(),
        )))
    }
}

#[expect(
    deprecated,
    reason = "the app's TLS uses ring, and rustls marks it for having no post-quantum keys"
)]
pub(crate) fn ring() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}
