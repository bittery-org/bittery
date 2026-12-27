//! A scanned leaf public key is the trust anchor for this connection. The issuer is irrelevant.
//! rustls still has to verify the peer's handshake signature before sending any HTTP bytes.
use bittery_client_core::TlsPin;
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{
        aws_lc_rs, verify_tls12_signature, verify_tls13_signature, WebPkiSupportedAlgorithms,
    },
    pki_types::{CertificateDer, ServerName, UnixTime},
    CertificateError, ClientConfig, DigitallySignedStruct, Error, SignatureScheme,
};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use x509_parser::prelude::{parse_x509_certificate, ASN1Time};

#[derive(Debug)]
struct Pinned {
    pin: TlsPin,
    algorithms: WebPkiSupportedAlgorithms,
}

pub(super) fn config(pin: TlsPin) -> Result<ClientConfig, Error> {
    let provider = aws_lc_rs::default_provider();
    let algorithms = provider.signature_verification_algorithms;
    Ok(ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pinned { pin, algorithms }))
        .with_no_client_auth())
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        _ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let invalid = |_| CertificateError::BadEncoding;
        let leaf = webpki::EndEntityCert::try_from(end_entity).map_err(invalid)?;
        let key: TlsPin = Sha256::digest(leaf.subject_public_key_info().as_ref()).into();
        if key != self.pin {
            return Err(CertificateError::ApplicationVerificationFailure.into());
        }
        leaf.verify_is_valid_for_subject_name(name)
            .map_err(|_| CertificateError::NotValidForName)?;

        // webpki normally checks dates and usage while building a chain to a CA. Here there is no CA.
        let (rest, cert) =
            parse_x509_certificate(end_entity).map_err(|_| CertificateError::BadEncoding)?;
        if !rest.is_empty() {
            return Err(CertificateError::BadEncoding.into());
        }
        let now = ASN1Time::from_timestamp(now.as_secs() as i64)
            .map_err(|_| CertificateError::BadEncoding)?;
        if !cert.validity().is_valid_at(now) {
            return Err(CertificateError::Expired.into());
        }
        let usage = cert
            .key_usage()
            .map_err(|_| CertificateError::BadEncoding)?;
        let extended = cert
            .extended_key_usage()
            .map_err(|_| CertificateError::BadEncoding)?;
        if cert.is_ca()
            || usage.is_some_and(|it| !it.value.digital_signature())
            || extended.is_some_and(|it| !it.value.server_auth && !it.value.any)
        {
            return Err(CertificateError::InvalidPurpose.into());
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(message, cert, signature, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(message, cert, signature, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// Keep a key change distinct from a network outage, including through tokio's I/O error.
pub fn is_key_mismatch(error: &reqwest::Error) -> bool {
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(error) = cause {
        if matches!(
            error.downcast_ref::<Error>(),
            Some(Error::InvalidCertificate(
                CertificateError::ApplicationVerificationFailure
            ))
        ) {
            return true;
        }
        cause = match error
            .downcast_ref::<std::io::Error>()
            .and_then(|io| io.get_ref())
        {
            Some(inner) => Some(inner),
            None => error.source(),
        };
    }
    false
}
