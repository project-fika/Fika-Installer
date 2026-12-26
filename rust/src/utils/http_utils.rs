use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rustls::crypto::CryptoProvider;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

fn crypto_provider() -> Arc<CryptoProvider> {
    static PROVIDER: OnceLock<Arc<CryptoProvider>> = OnceLock::new();
    #[allow(deprecated)]
    let init = || Arc::new(rustls::crypto::ring::default_provider());
    PROVIDER.get_or_init(init).clone()
}

pub fn build_standard_agent(timeout: Option<Duration>) -> Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::WebPki)
        .unversioned_rustls_crypto_provider(crypto_provider())
        .build();
    let config = Agent::config_builder()
        .tls_config(tls)
        .timeout_global(timeout)
        .http_status_as_error(true)
        .build();
    config.new_agent()
}

pub fn build_insecure_agent(timeout: Option<Duration>) -> Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .disable_verification(true)
        .unversioned_rustls_crypto_provider(crypto_provider())
        .build();
    let config = Agent::config_builder()
        .tls_config(tls)
        .timeout_global(timeout)
        .http_status_as_error(false)
        .build();
    config.new_agent()
}
