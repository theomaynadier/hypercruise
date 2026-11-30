//! Client HTTP commun (carte, géocodage). Sur Android, TLS avec les racines `webpki-roots`
//! (le vérificateur de la plateforme exigerait du code Java absent de l'APK).

pub fn client_builder() -> reqwest::blocking::ClientBuilder {
    let b = reqwest::blocking::Client::builder();
    #[cfg(target_os = "android")]
    let b = b.use_preconfigured_tls(android_tls());
    b
}

#[cfg(target_os = "android")]
fn android_tls() -> rustls::ClientConfig {
    use std::sync::Arc;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("versions TLS par défaut")
        .with_root_certificates(roots)
        .with_no_client_auth()
}
