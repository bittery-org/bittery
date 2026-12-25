//! Whether a website says that an app on Android is its own. Its Digital Asset Links have to name the
//! package together with a certificate that signed it, because anybody can take the name of a package.
use super::*;
use crate::http_transport::{HttpDispatch, HttpMethod, HttpResponse};
use crate::protocol::PhoneApp;
use serde::Deserialize;

const RELATION: &str = "delegate_permission/common.get_login_creds";
const PATIENCE_MS: u64 = 10_000;
const MAX_BYTES: u32 = 512 * 1024;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct AppLink {
    host: String,
    app: PhoneApp,
}

#[derive(Deserialize)]
struct Statement {
    relation: Vec<String>,
    target: Target,
}

#[derive(Deserialize)]
struct Target {
    namespace: String,
    #[serde(default)]
    package_name: String,
    #[serde(default)]
    sha256_cert_fingerprints: Vec<String>,
}

/// `14:6D:E9:…` as `146de9…`. `None` for anything that is no SHA-256.
fn fingerprint(text: &str) -> Option<String> {
    let hex: String = text.chars().filter(|sign| *sign != ':').collect();
    (hex.len() == 64 && hex.bytes().all(|sign| sign.is_ascii_hexdigit()))
        .then(|| hex.to_ascii_lowercase())
}

/// Each certificate in the one form that they are compared in. `None` if one of them is none.
pub(super) fn with_fingerprints(app: PhoneApp) -> Option<PhoneApp> {
    let certificates = app.certificates.iter().map(|it| fingerprint(it));
    Some(PhoneApp {
        certificates: certificates.collect::<Option<_>>()?,
        ..app
    })
}

/// One statement that nobody understands takes nothing away from the others.
fn names(body: &[u8], app: &PhoneApp) -> bool {
    let statements: Vec<serde_json::Value> = serde_json::from_slice(body).unwrap_or_default();
    let mut statements = statements
        .into_iter()
        .filter_map(|it| serde_json::from_value::<Statement>(it).ok());
    statements.any(|Statement { relation, target }| {
        let mut named = target.sha256_cert_fingerprints.iter();
        relation.iter().any(|it| it == RELATION)
            && target.namespace == "android_app"
            && target.package_name == app.package_name
            && named.any(|it| fingerprint(it).is_some_and(|it| app.certificates.contains(&it)))
    })
}

impl Runtime {
    /// A yes counts until the next Lock, and a no is asked again. No answer is a no.
    pub(super) async fn is_app_of(
        &self,
        host: &str,
        app: &PhoneApp,
        cancellation: &RequestCancellation,
    ) -> bool {
        let Some(app) = with_fingerprints(app.clone()) else {
            return false;
        };
        // Nobody could tell it from another app, whatever the website says.
        if app.certificates.is_empty() {
            return false;
        }
        let link = AppLink {
            host: host.to_owned(),
            app,
        };
        if self.access().app_links.contains(&link) {
            return true;
        }
        // It says nothing about Bittery or the person.
        let request = HttpDispatch::new(
            HttpMethod::Get,
            format!("https://{host}/.well-known/assetlinks.json"),
            Vec::new(),
            Vec::new(),
            MAX_BYTES,
        );
        let answer = self.http_transport.execute(request, cancellation.clone());
        let answer = crate::device_timer::within(&*self.device_timer, PATIENCE_MS, answer).await;
        // No host follows a redirect, so another website cannot answer for this one.
        let Some(Ok(HttpResponse::Completed {
            status: 200, body, ..
        })) = answer
        else {
            return false;
        };
        let is_named = names(&body, &link.app);
        if is_named {
            self.access().app_links.insert(link);
        }
        is_named
    }
}
