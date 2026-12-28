use std::{fmt, path::PathBuf, time::Duration};

pub(crate) mod share_links;
use share_links::ShareLinks;

use lettre::message::Mailbox;

use crate::{
    data_folder::{postgres, DataFolder, Secrets},
    domains::door::DoorKey,
};

const DEFAULT_DATABASE_MAX_CONNECTIONS: u32 = 5;
const DEFAULT_DATABASE_ACQUIRE_TIMEOUT_SECONDS: u64 = 5;
const DEFAULT_REQUEST_TIMEOUT_SECONDS: u64 = 30;
/// What the image sets. Browsers trust it without HTTPS, so somebody can try Bittery before anything else is set up.
pub(crate) const ADDRESS_ON_THIS_COMPUTER: &str = "http://localhost:3000";

#[derive(Clone)]
pub struct Config {
    pub database: DatabaseConfig,
    pub auth: AuthConfig,
    pub(crate) smtp: Option<SmtpConfig>,
    pub storage: StorageConfig,
    pub server: ServerConfig,
    pub rate_limit: RateLimitConfig,
}

#[derive(Clone)]
pub struct DatabaseConfig {
    pub url: String,
    pub max_connections: u32,
    pub acquire_timeout: Duration,
}

#[derive(Clone)]
pub struct AuthConfig {
    pub jwt_secret: String,
    pub dev_stubs_enabled: bool,
    pub dev_mail_outbox: Option<PathBuf>,
}

/// The mail server that sends for this Server.
#[derive(Clone)]
pub(crate) struct SmtpConfig {
    pub(crate) host: String,
    pub(crate) port: u16,
    /// User name and password. A mail server may also know this Server by its address.
    pub(crate) credentials: Option<(String, String)>,
    pub(crate) from: Mailbox,
    pub(crate) tls: SmtpTls,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SmtpTls {
    FromTheStart,
    /// The connection has to switch to TLS before anything is sent.
    StartTls,
    None,
}

#[derive(Clone)]
pub struct StorageConfig {
    pub s3: Option<S3Config>,
    /// Used when there is no S3 service.
    pub(crate) folder: Option<FolderConfig>,
    pub cdn_url: Option<String>,
}

#[derive(Clone)]
pub(crate) struct FolderConfig {
    pub(crate) folder: DataFolder,
    /// Where clients reach this Server.
    pub(crate) address: String,
    /// What the key for the signatures is made from.
    pub(crate) secret: String,
}

#[derive(Clone)]
pub struct S3Config {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    /// The bucket is a subdomain of the endpoint, and otherwise the first part of the path.
    pub is_bucket_in_host: bool,
}

#[derive(Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub allow_insecure_http: bool,
    pub trust_proxy_mode: TrustProxyMode,
    pub cors_origin: Option<String>,
    pub web_app_url: String,
    pub(crate) share_links: ShareLinks,
    /// The Web app with its headers, if this Server serves it as well.
    pub(crate) web_dir: Option<PathBuf>,
    pub(crate) door: DoorKey,
    /// The Server terminates TLS for direct connections.
    pub(crate) direct_https: bool,
    /// Fingerprint of the key presented to a paired device, whether here or at a proxy.
    pub(crate) tls_spki_sha256: Option<String>,
    pub request_timeout: Duration,
    /// How much the files of one person can have together.
    pub file_limit_megabytes: u32,
}

impl ServerConfig {
    pub fn bind_address(&self) -> String {
        self.bind_address_on(self.port)
    }

    /// Whether a client that calls the Server like this means this one: by the key that a Device was paired with, by
    /// the address that people open, or by another one that the operator has named. A Server that is only for its own
    /// computer goes by every name of that, because nobody else can be there.
    pub(crate) fn is_called(&self, name: &str) -> bool {
        if let Some(key) = name.strip_prefix("key:") {
            return self.tls_spki_sha256.as_deref() == Some(key);
        }
        let Some(origin) = name.strip_prefix("origin:") else {
            return false;
        };
        let origin_of = |address: &str| {
            let url = url::Url::parse(address.trim()).ok()?;
            Some((url.origin().ascii_serialization(), is_this_computer(&url)))
        };
        let Some((called, is_here)) = origin_of(origin).filter(|(exact, _)| exact == origin) else {
            return false;
        };
        let others = self.cors_origin.iter().flat_map(|all| all.split(','));
        let mut own = others.chain([self.web_app_url.as_str()]);
        let is_only_here = origin_of(&self.web_app_url).is_some_and(|(_, is_here)| is_here);
        is_here && is_only_here
            || own.any(|address| origin_of(address).is_some_and(|(own, _)| own == called))
    }

    pub(crate) fn bind_address_on(&self, port: u16) -> String {
        format!("{}:{port}", self.host)
    }
}

fn is_this_computer(url: &url::Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(name)) => name == "localhost",
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

#[derive(Clone)]
pub struct RateLimitConfig {
    pub login_ip: i64,
    pub login_email: i64,
    pub signup_ip: i64,
    pub signup_email: i64,
    pub recovery_request: i64,
    pub auth_ip: i64,
    pub account_mutation: i64,
    pub key_rotation: i64,
    pub device_revoke: i64,
    pub device_rename: i64,
    pub share_link_daily: i64,
    pub recovery_verify_max: i64,
    pub recovery_verify_lock: Duration,
    pub share_email_verify_max: i64,
    pub share_email_verify_lock: Duration,
}

/// How the client IP is derived, per `TRUST_PROXY_MODE`.
///
/// Forwarding headers are client-supplied: anything reaching the server without
/// passing through a proxy that overwrites them can put an arbitrary value
/// there. Default to `None` and opt in only behind such a proxy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrustProxyMode {
    None,
    Cloudflare,
    Forwarded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    message: String,
}

impl ConfigError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Whether this Server can send mail. The development outbox counts.
    pub(crate) fn sends_mail(&self) -> bool {
        self.smtp.is_some() || self.auth.dev_stubs_enabled
    }

    pub fn from_env() -> Result<Self, ConfigError> {
        let config = Self::from_lookup(|name| std::env::var(name).ok())?;
        if config.server.direct_https {
            return Err(ConfigError::new(
                "BITTERY_HTTPS_URL needs a persistent BITTERY_DATA_DIR",
            ));
        }
        Ok(config)
    }

    /// Whatever the environment leaves open comes from the data folder.
    pub(crate) fn from_env_and_folder(
        folder: &DataFolder,
        secrets: &Secrets,
    ) -> Result<Self, ConfigError> {
        Self::with_folder(|name| std::env::var(name).ok(), folder, secrets)
    }

    /// Desktop calls the router directly. A Server that happens to be configured in the
    /// environment must never supply its database, bucket, secrets, mail or development options.
    pub(crate) fn desktop(folder: &DataFolder, secrets: &Secrets) -> Result<Self, ConfigError> {
        let mut config = Self::with_folder(
            |name| match name {
                "WEB_APP_URL" => Some("http://127.0.0.1:0".into()),
                "HOST" => Some("127.0.0.1".into()),
                _ => None,
            },
            folder,
            secrets,
        )?;
        config.server.share_links = ShareLinks::Desktop(Default::default());
        Ok(config)
    }

    fn with_folder(
        lookup: impl Fn(&str) -> Option<String>,
        folder: &DataFolder,
        secrets: &Secrets,
    ) -> Result<Self, ConfigError> {
        let mut config = Self::from_lookup(|name| {
            lookup(name)
                .filter(|value| !value.trim().is_empty())
                .or_else(|| match name {
                    "DATABASE_URL" => Some(postgres::url(folder)),
                    "JWT_SECRET" => Some(secrets.jwt_secret.clone()),
                    "BITTERY_DOOR_KEY" => Some(secrets.door_key.clone()),
                    _ => None,
                })
        })?;
        config.storage.folder = Some(FolderConfig {
            folder: folder.clone(),
            address: config.server.web_app_url.clone(),
            secret: config.auth.jwt_secret.clone(),
        });
        Ok(config)
    }

    fn from_lookup(mut lookup: impl FnMut(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let production = optional(&mut lookup, "NODE_ENV")
            .is_some_and(|environment| environment.eq_ignore_ascii_case("production"));
        let database_max_connections = match optional(&mut lookup, "DATABASE_MAX_CONNECTIONS") {
            Some(value) => parse_positive(&value, "DATABASE_MAX_CONNECTIONS")?,
            None if production => {
                return Err(ConfigError::new(
                    "DATABASE_MAX_CONNECTIONS is required when NODE_ENV=production",
                ))
            }
            None => DEFAULT_DATABASE_MAX_CONNECTIONS,
        };
        let database_acquire_timeout = positive_seconds(
            optional(&mut lookup, "DATABASE_ACQUIRE_TIMEOUT_SECONDS"),
            "DATABASE_ACQUIRE_TIMEOUT_SECONDS",
            DEFAULT_DATABASE_ACQUIRE_TIMEOUT_SECONDS,
        )?;

        let direct = optional(&mut lookup, "BITTERY_HTTPS_URL");
        let direct_https = direct.is_some();
        let web_app_url = direct.or_else(|| optional(&mut lookup, "WEB_APP_URL")).ok_or_else(|| {
            ConfigError::new(
                "WEB_APP_URL is required. It is the address people open in the browser, for example https://bittery.example.com",
            )
        })?;
        let port = optional(&mut lookup, "PORT")
            .map(|value| parse_positive(&value, "PORT"))
            .transpose()?
            .unwrap_or(3000);
        let web_dir = optional(&mut lookup, "BITTERY_WEB_DIR").map(PathBuf::from);
        let share_links = match optional(&mut lookup, "SHARE_LINK_URL") {
            None => ShareLinks::Private,
            Some(value) => {
                let origin = share_links::origin(&value, &web_app_url)?;
                let share_port = optional(&mut lookup, "SHARE_LINK_PORT")
                    .map(|value| parse_positive(&value, "SHARE_LINK_PORT"))
                    .transpose()?
                    .unwrap_or(3031);
                if share_port == port || web_dir.is_none() {
                    return Err(ConfigError::new(
                        "SHARE_LINK_URL needs the one container and a separate SHARE_LINK_PORT",
                    ));
                }
                let proxy = optional(&mut lookup, "SHARE_LINK_PROXY_IP")
                    .map(|value| {
                        value.parse().map_err(|_| {
                            invalid("SHARE_LINK_PROXY_IP", "the IP address of the proxy")
                        })
                    })
                    .transpose()?;
                ShareLinks::Proxy {
                    origin,
                    port: share_port,
                    proxy,
                }
            }
        };
        let tls_spki_sha256 = optional(&mut lookup, "BITTERY_TLS_SPKI_SHA256");
        if direct_https || tls_spki_sha256.is_some() {
            let valid = url::Url::parse(&web_app_url).is_ok_and(|url| {
                url.scheme() == "https"
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url.query().is_none()
                    && url.fragment().is_none()
                    && url.path() == "/"
                    && url.port() != Some(0)
                    && url.host().is_some_and(|host| match host {
                        url::Host::Ipv4(ip) => !ip.is_unspecified() && !ip.is_loopback(),
                        url::Host::Ipv6(ip) => {
                            let ip = std::net::IpAddr::V6(ip).to_canonical();
                            !ip.is_unspecified() && !ip.is_loopback()
                        }
                        url::Host::Domain(name) => {
                            let name = name.trim_end_matches('.');
                            !name.is_empty()
                                && name != "localhost"
                                && !name.ends_with(".localhost")
                                && !name.contains('*')
                        }
                    })
            });
            if direct_https && (!valid || tls_spki_sha256.is_some()) {
                return Err(ConfigError::new("BITTERY_HTTPS_URL needs a reachable HTTPS origin such as https://192.168.1.20:3000 and no proxy fingerprint"));
            }
            if !valid
                || tls_spki_sha256.as_ref().is_some_and(|value| {
                    value.len() != 64 || !value.bytes().all(|c| c.is_ascii_hexdigit())
                })
            {
                return Err(invalid(
                    "BITTERY_TLS_SPKI_SHA256",
                    "64 hexadecimal digits and a reachable HTTPS WEB_APP_URL",
                ));
            }
        }
        let tls_spki_sha256 = tls_spki_sha256.map(|pin| pin.to_ascii_lowercase());
        let jwt_secret = jwt_secret(&mut lookup)?;
        let s3_values = [
            optional(&mut lookup, "BITTERY_STORAGE_ENDPOINT"),
            optional(&mut lookup, "BITTERY_STORAGE_BUCKET"),
            optional(&mut lookup, "BITTERY_STORAGE_ACCESS_KEY_ID"),
            optional(&mut lookup, "BITTERY_STORAGE_SECRET_ACCESS_KEY"),
        ];
        let s3 = match s3_values {
            [None, None, None, None] => None,
            [Some(endpoint), Some(bucket), Some(access_key_id), Some(secret_access_key)] => {
                Some(S3Config {
                    endpoint,
                    region: optional(&mut lookup, "BITTERY_STORAGE_REGION")
                        .unwrap_or_else(|| "auto".to_string()),
                    bucket,
                    access_key_id,
                    secret_access_key,
                    is_bucket_in_host: match optional(&mut lookup, "BITTERY_STORAGE_URL_STYLE")
                        .as_deref()
                    {
                        None | Some("path") => false,
                        Some("virtual") => true,
                        Some(_) => {
                            return Err(invalid("BITTERY_STORAGE_URL_STYLE", "path or virtual"))
                        }
                    },
                })
            }
            _ => {
                return Err(ConfigError::new(
                    "BITTERY_STORAGE_ENDPOINT, BITTERY_STORAGE_BUCKET, BITTERY_STORAGE_ACCESS_KEY_ID, and BITTERY_STORAGE_SECRET_ACCESS_KEY must be set together",
                ))
            }
        };

        let dev_stubs_enabled = boolean(
            optional(&mut lookup, "BITTERY_ENABLE_DEV_AUTH_STUBS"),
            "BITTERY_ENABLE_DEV_AUTH_STUBS",
            false,
        )?;
        if production && dev_stubs_enabled {
            return Err(ConfigError::new(
                "BITTERY_ENABLE_DEV_AUTH_STUBS cannot be enabled in production",
            ));
        }

        Ok(Self {
            database: DatabaseConfig {
                url: required(&mut lookup, "DATABASE_URL")?,
                max_connections: database_max_connections,
                acquire_timeout: database_acquire_timeout,
            },
            auth: AuthConfig {
                jwt_secret,
                dev_stubs_enabled,
                dev_mail_outbox: optional(&mut lookup, "BITTERY_DEV_MAIL_OUTBOX")
                    .map(PathBuf::from),
            },
            smtp: smtp_config(&mut lookup)?,
            storage: StorageConfig {
                // The Server shows pictures itself, so nobody has to name an address for them.
                cdn_url: optional(&mut lookup, "BITTERY_STORAGE_CDN_URL").or_else(|| {
                    s3.as_ref()
                        .map(|_| format!("{}/cdn", web_app_url.trim_end_matches('/')))
                }),
                s3,
                folder: None,
            },
            server: ServerConfig {
                host: optional(&mut lookup, "HOST").unwrap_or_else(|| "0.0.0.0".to_string()),
                port,
                share_links,
                allow_insecure_http: boolean(
                    optional(&mut lookup, "BITTERY_ALLOW_INSECURE_HTTP"),
                    "BITTERY_ALLOW_INSECURE_HTTP",
                    false,
                )?,
                trust_proxy_mode: match optional(&mut lookup, "TRUST_PROXY_MODE")
                    .map(|value| value.to_ascii_lowercase())
                    .as_deref()
                {
                    None | Some("none") => TrustProxyMode::None,
                    Some(_) if direct_https => {
                        return Err(invalid("TRUST_PROXY_MODE", "none for direct HTTPS"))
                    }
                    Some("cloudflare") => TrustProxyMode::Cloudflare,
                    Some("forwarded") | Some("proxy") => TrustProxyMode::Forwarded,
                    Some(_) => {
                        return Err(invalid(
                            "TRUST_PROXY_MODE",
                            "none, cloudflare, or forwarded",
                        ))
                    }
                },
                cors_origin: optional(&mut lookup, "CORS_ORIGIN"),
                web_app_url,
                web_dir,
                door: door_key(&mut lookup, production)?,
                direct_https,
                tls_spki_sha256,
                request_timeout: positive_seconds(
                    optional(&mut lookup, "REQUEST_TIMEOUT_SECONDS"),
                    "REQUEST_TIMEOUT_SECONDS",
                    DEFAULT_REQUEST_TIMEOUT_SECONDS,
                )?,
                file_limit_megabytes: positive_u32(&mut lookup, "FILE_LIMIT_PER_USER_MB", 5120)?,
            },
            rate_limit: RateLimitConfig {
                login_ip: positive_i64(&mut lookup, "RATE_LIMIT_LOGIN_IP", 20)?,
                login_email: positive_i64(&mut lookup, "RATE_LIMIT_LOGIN_EMAIL", 10)?,
                signup_ip: positive_i64(&mut lookup, "RATE_LIMIT_SIGNUP_IP", 10)?,
                signup_email: positive_i64(&mut lookup, "RATE_LIMIT_SIGNUP_EMAIL", 5)?,
                recovery_request: positive_i64(&mut lookup, "RATE_LIMIT_RECOVERY_REQUEST", 5)?,
                auth_ip: positive_i64(&mut lookup, "RATE_LIMIT_AUTH_IP", 30)?,
                account_mutation: positive_i64(&mut lookup, "RATE_LIMIT_ACCOUNT_MUTATION", 5)?,
                key_rotation: positive_i64(&mut lookup, "RATE_LIMIT_KEY_ROTATION", 100)?,
                device_revoke: positive_i64(&mut lookup, "RATE_LIMIT_DEVICE_REVOKE", 10)?,
                device_rename: positive_i64(&mut lookup, "RATE_LIMIT_DEVICE_RENAME", 30)?,
                share_link_daily: positive_i64(&mut lookup, "SHARE_LINK_DAILY_LIMIT", 50)?,
                recovery_verify_max: positive_i64(
                    &mut lookup,
                    "RATE_LIMIT_RECOVERY_VERIFY_MAX",
                    5,
                )?,
                recovery_verify_lock: positive_minutes(
                    &mut lookup,
                    "RATE_LIMIT_RECOVERY_LOCK_MINUTES",
                    15,
                )?,
                share_email_verify_max: positive_i64(
                    &mut lookup,
                    "RATE_LIMIT_SHARE_EMAIL_VERIFY_MAX",
                    5,
                )?,
                share_email_verify_lock: positive_minutes(
                    &mut lookup,
                    "RATE_LIMIT_SHARE_EMAIL_VERIFY_LOCK_MINUTES",
                    15,
                )?,
            },
        })
    }

    #[cfg(test)]
    pub(crate) fn for_test() -> Self {
        Self::for_test_with(&[])
    }

    #[cfg(test)]
    pub(crate) fn for_test_with(overrides: &[(&str, &str)]) -> Self {
        Self::from_lookup(|name| {
            overrides
                .iter()
                .find_map(|(key, value)| (*key == name).then(|| (*value).to_string()))
                .or_else(|| match name {
                    "DATABASE_URL" => Some("postgres://test:test@127.0.0.1/test".to_string()),
                    "JWT_SECRET" => Some("bittery-test-jwt-secret-for-tests-only".to_string()),
                    "BITTERY_ENABLE_DEV_AUTH_STUBS" => Some("true".to_string()),
                    "WEB_APP_URL" => Some("https://bittery.test".to_string()),
                    "BITTERY_DOOR_KEY" => Some(crate::test_support::TEST_DOOR_KEY.to_string()),
                    _ => None,
                })
        })
        .expect("fixed test configuration should be valid")
    }
}

/// Stands in `.env.example`, so everybody knows it.
const DEVELOPMENT_DOOR_KEY: &str = "devd-evde-vdev-devd-evde";

/// Says what is missing and how to make one, and never what was there.
fn door_key(
    lookup: &mut impl FnMut(&str) -> Option<String>,
    production: bool,
) -> Result<DoorKey, ConfigError> {
    let key = optional(lookup, "BITTERY_DOOR_KEY")
        .and_then(|value| DoorKey::parse(&value))
        .ok_or_else(|| {
            ConfigError::new(
                "BITTERY_DOOR_KEY is required. It is the secret part of the address, 20 characters of 23456789abcdefghjkmnpqrstuvwxyz. Make one with: head -c 4096 /dev/urandom | LC_ALL=C tr -dc 23456789abcdefghjkmnpqrstuvwxyz | head -c 20",
            )
        })?;
    if production && key.opens(DEVELOPMENT_DOOR_KEY) {
        return Err(ConfigError::new(
            "BITTERY_DOOR_KEY still has the value for development, which everybody can read in the source code. Make one of your own with: head -c 4096 /dev/urandom | LC_ALL=C tr -dc 23456789abcdefghjkmnpqrstuvwxyz | head -c 20",
        ));
    }
    Ok(key)
}

fn smtp_config(
    lookup: &mut impl FnMut(&str) -> Option<String>,
) -> Result<Option<SmtpConfig>, ConfigError> {
    let host = optional(lookup, "SMTP_HOST");
    let port = optional(lookup, "SMTP_PORT");
    let username = optional(lookup, "SMTP_USERNAME");
    // Spaces at the ends may belong to a password.
    let password = lookup("SMTP_PASSWORD").filter(|value| !value.trim().is_empty());
    let from = optional(lookup, "MAIL_FROM");
    let tls = optional(lookup, "SMTP_TLS");

    let (host, from) = match (host, from) {
        (Some(host), Some(from)) => (host, from),
        (None, None)
            if port.is_none() && username.is_none() && password.is_none() && tls.is_none() =>
        {
            return Ok(None)
        }
        _ => {
            return Err(ConfigError::new(
                "SMTP_HOST and MAIL_FROM are both required to send mail. Remove every SMTP_ setting and MAIL_FROM for a server that sends none",
            ))
        }
    };
    let port = port
        .map(|value| parse_positive(&value, "SMTP_PORT"))
        .transpose()?
        .unwrap_or(587);
    Ok(Some(SmtpConfig {
        host,
        port,
        credentials: match (username, password) {
            (Some(username), Some(password)) => Some((username, password)),
            (None, None) => None,
            _ => {
                return Err(ConfigError::new(
                    "SMTP_USERNAME and SMTP_PASSWORD must be set together",
                ))
            }
        },
        from: from.parse().map_err(|_| {
            ConfigError::new(
                "MAIL_FROM must be an email address, for example Bittery <bittery@example.com>",
            )
        })?,
        tls: match tls.map(|value| value.to_ascii_lowercase()).as_deref() {
            None if port == 465 => SmtpTls::FromTheStart,
            None => SmtpTls::StartTls,
            Some("none") => SmtpTls::None,
            Some(_) => {
                return Err(ConfigError::new(
                    "SMTP_TLS can only be none. Leave it out to send with TLS",
                ))
            }
        },
    }))
}

fn required(
    lookup: &mut impl FnMut(&str) -> Option<String>,
    name: &'static str,
) -> Result<String, ConfigError> {
    optional(lookup, name).ok_or_else(|| ConfigError::new(format!("{name} is required")))
}

/// Tokens, codes and sign-ins hang on it, so it must be nothing that somebody has thought up.
fn jwt_secret(lookup: &mut impl FnMut(&str) -> Option<String>) -> Result<String, ConfigError> {
    lookup("JWT_SECRET")
        .filter(|value| value.trim().chars().count() >= 32)
        .ok_or_else(|| {
            ConfigError::new(
                "JWT_SECRET is required and needs at least 32 random characters. Make one with: openssl rand -hex 32",
            )
        })
}

fn optional(lookup: &mut impl FnMut(&str) -> Option<String>, name: &str) -> Option<String> {
    lookup(name)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn parse_positive<T>(value: &str, name: &'static str) -> Result<T, ConfigError>
where
    T: std::str::FromStr + PartialOrd + From<u8>,
{
    let parsed = value
        .parse::<T>()
        .map_err(|_| ConfigError::new(format!("{name} must be a positive integer")))?;
    if parsed <= T::from(0) {
        return Err(ConfigError::new(format!(
            "{name} must be a positive integer"
        )));
    }
    Ok(parsed)
}

fn positive_seconds(
    value: Option<String>,
    name: &'static str,
    default: u64,
) -> Result<Duration, ConfigError> {
    Ok(Duration::from_secs(match value {
        Some(value) => parse_positive(&value, name)?,
        None => default,
    }))
}

fn positive_i64(
    lookup: &mut impl FnMut(&str) -> Option<String>,
    name: &'static str,
    default: i64,
) -> Result<i64, ConfigError> {
    match optional(lookup, name) {
        Some(value) => parse_positive(&value, name),
        None => Ok(default),
    }
}

fn positive_u32(
    lookup: &mut impl FnMut(&str) -> Option<String>,
    name: &'static str,
    default: u32,
) -> Result<u32, ConfigError> {
    optional(lookup, name).map_or(Ok(default), |value| parse_positive(&value, name))
}

fn positive_minutes(
    lookup: &mut impl FnMut(&str) -> Option<String>,
    name: &'static str,
    default: i64,
) -> Result<Duration, ConfigError> {
    let minutes = positive_i64(lookup, name, default)?;
    let seconds = u64::try_from(minutes)
        .ok()
        .and_then(|minutes| minutes.checked_mul(60))
        .ok_or_else(|| ConfigError::new(format!("{name} is too large")))?;
    Ok(Duration::from_secs(seconds))
}

fn boolean(value: Option<String>, name: &'static str, default: bool) -> Result<bool, ConfigError> {
    match value.as_deref().map(str::to_ascii_lowercase).as_deref() {
        None => Ok(default),
        Some("1" | "true" | "yes" | "on") => Ok(true),
        Some("0" | "false" | "no" | "off") => Ok(false),
        Some(_) => Err(ConfigError::new(format!("{name} must be true or false"))),
    }
}

fn invalid(name: &'static str, expected: &'static str) -> ConfigError {
    ConfigError::new(format!("{name} must be one of: {expected}"))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn parse(values: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let values = values
            .iter()
            .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
            .collect::<HashMap<_, _>>();
        Config::from_lookup(|name| values.get(name).cloned())
    }

    fn required_values() -> Vec<(&'static str, &'static str)> {
        vec![
            ("DATABASE_URL", "postgres://localhost/bittery"),
            ("JWT_SECRET", "test-jwt-secret-with-enough-characters"),
            ("WEB_APP_URL", "https://bittery.test"),
            ("BITTERY_DOOR_KEY", "k7qm-x2pd-9rtw-h4vz-c3nb"),
        ]
    }

    #[test]
    fn only_a_configured_share_origin_opens_the_second_listener() {
        let mut settings = required_values();
        settings.push(("SHARE_LINK_PORT", "57251"));
        assert!(matches!(
            parse(&settings).unwrap().server.share_links,
            ShareLinks::Private
        ));
        settings.push(("SHARE_LINK_URL", "https://share.example"));
        assert!(parse(&settings).is_err());
        settings.push(("BITTERY_WEB_DIR", "web"));
        settings.push(("SHARE_LINK_PROXY_IP", "127.0.0.1"));
        settings.push(("BITTERY_HTTPS_URL", "https://private.example"));
        let config = parse(&settings).unwrap();
        assert_eq!(config.server.web_app_url, "https://private.example");
        assert_eq!(config.server.trust_proxy_mode, TrustProxyMode::None);
        assert!(matches!(
            config.server.share_links,
            ShareLinks::Proxy {
                port: 57251,
                proxy: Some(_),
                ..
            }
        ));
        for bad in [
            ("SHARE_LINK_PORT", "0"),
            ("SHARE_LINK_PORT", "3000"),
            ("SHARE_LINK_PROXY_IP", "anything"),
            ("SHARE_LINK_URL", "https://private.example"),
        ] {
            settings.push(bad);
            assert!(parse(&settings).is_err());
            settings.pop();
        }
    }

    #[test]
    fn only_a_whole_public_key_digest_and_https_make_a_pinned_device_link() {
        let digest = "AB".repeat(32);
        let mut values = required_values();
        let ordinary = parse(&values).unwrap();
        let address = crate::domains::door::whole_address(&ordinary.server);
        assert_eq!(
            crate::domains::door::device_address(&ordinary.server),
            address
        );
        values.push(("BITTERY_TLS_SPKI_SHA256", &digest));
        let pinned = parse(&values).unwrap();
        assert_eq!(
            crate::domains::door::device_address(&pinned.server),
            format!("{address}?pin={}", digest.to_lowercase())
        );
        assert_eq!(crate::domains::door::whole_address(&pinned.server), address);
        for bad in ["abcd", &"G".repeat(64), &"1".repeat(65)] {
            let mut values = required_values();
            values.push(("BITTERY_TLS_SPKI_SHA256", bad));
            assert!(parse(&values).is_err());
        }
        values.push(("WEB_APP_URL", "http://bittery.test"));
        assert!(parse(&values).is_err());
    }

    #[test]
    fn direct_https_needs_one_reachable_origin_and_uses_the_peer_address() {
        for bad in [
            "http://home.test",
            "https://localhost.",
            "https://local.localhost",
            "https://127.0.0.1",
            "https://[::1]",
            "https://[::ffff:127.0.0.1]",
            "https://0.0.0.0",
            "https://home.test:0",
            "https://home.test/open#secret",
            "https://person@home.test",
            "https://home.test?other",
            "https://*.test",
        ] {
            let mut values = required_values();
            values.push(("BITTERY_HTTPS_URL", bad));
            assert!(parse(&values).is_err(), "{bad}");
        }
        let mut values = required_values();
        values.push(("BITTERY_HTTPS_URL", "https://192.168.1.20:3000"));
        assert!(parse(&values).unwrap().server.direct_https);
        values.push(("TRUST_PROXY_MODE", "forwarded"));
        assert!(parse(&values).is_err());
        values.pop();
        let fingerprint = "ab".repeat(32);
        values.push(("BITTERY_TLS_SPKI_SHA256", &fingerprint));
        assert!(parse(&values).is_err());
    }

    #[test]
    fn no_server_starts_without_the_secret_part_of_its_address() {
        for wrong in [
            None,
            Some(""),
            Some("k7qm-x2pd-9rtw-h4vz"),
            Some("k7qm-x2pd-9rtw-h4vz-c3n!"),
        ] {
            let mut values = required_values();
            values.retain(|(name, _)| *name != "BITTERY_DOOR_KEY");
            values.extend(wrong.map(|wrong| ("BITTERY_DOOR_KEY", wrong)));
            let error = parse(&values)
                .err()
                .expect("a secret is required")
                .to_string();
            assert!(error.contains("BITTERY_DOOR_KEY") && error.contains("/dev/urandom"));
            assert!(!error.contains("k7qm"));
        }
    }

    /// The template of Railway starts without a question, so it has to bring everything by itself.
    #[test]
    fn the_template_for_railway_starts_the_server() {
        let template: serde_json::Value =
            serde_json::from_str(include_str!("../../../../deploy/railway/template.json")).unwrap();
        let services = template["services"].as_array().unwrap();
        let server = services.iter().find(|it| it["name"] == "Server").unwrap();
        let made = regex::Regex::new(r#"\$\{\{secret\((\d+)(?:, "(\w+)")?\)\}\}"#).unwrap();
        let named = regex::Regex::new(r"\$\{\{[^}]+\}\}").unwrap();
        let values: std::collections::HashMap<String, String> = server["variables"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, variable)| {
                // What Railway puts in there when somebody uses the template.
                let value = variable["value"].as_str().unwrap();
                let value = made.replace_all(value, |found: &regex::Captures| {
                    let signs = found.get(2).map_or("x", |signs| signs.as_str());
                    signs
                        .chars()
                        .cycle()
                        .take(found[1].parse().unwrap())
                        .collect::<String>()
                });
                (
                    name.clone(),
                    named.replace_all(&value, "named.example").into_owned(),
                )
            })
            .chain([("NODE_ENV".to_owned(), "production".to_owned())])
            .collect();

        let config = Config::from_lookup(|name| values.get(name).cloned()).unwrap();
        assert_eq!(config.server.port, 3000);
        assert_eq!(config.server.web_app_url, "https://named.example");
        assert_eq!(config.server.trust_proxy_mode, TrustProxyMode::Forwarded);
        assert!(config.storage.s3.unwrap().is_bucket_in_host);
    }

    #[test]
    fn the_secret_for_development_opens_no_server_in_production() {
        for written in ["devd-evde-vdev-devd-evde", "DEVDEVDEVDEVDEVDEVDE"] {
            let mut values = required_values();
            values.retain(|(name, _)| *name != "BITTERY_DOOR_KEY");
            values.push(("BITTERY_DOOR_KEY", written));
            assert!(parse(&values).is_ok());
            values.extend([
                ("NODE_ENV", "production"),
                ("DATABASE_MAX_CONNECTIONS", "5"),
            ]);
            let error = parse(&values).err().unwrap().to_string();
            assert!(error.contains("BITTERY_DOOR_KEY still has the value for development"));
        }
    }

    #[test]
    fn startup_config_parses_defaults_and_groups_secrets() {
        let config = parse(&required_values()).expect("minimal development config should parse");

        assert_eq!(config.database.max_connections, 5);
        assert_eq!(config.database.acquire_timeout, Duration::from_secs(5));
        assert_eq!(config.server.request_timeout, Duration::from_secs(30));
        assert_eq!(config.rate_limit.login_ip, 20);
        assert_eq!(config.rate_limit.account_mutation, 5);
        assert_eq!(config.rate_limit.key_rotation, 100);
        assert_eq!(config.rate_limit.device_revoke, 10);
        assert_eq!(config.rate_limit.device_rename, 30);
        assert!(config.storage.s3.is_none());
        assert_eq!(config.server.file_limit_megabytes, 5 * 1024);
        assert_eq!(config.server.bind_address(), "0.0.0.0:3000");

        let mut case_insensitive = required_values();
        case_insensitive.extend([("TRUST_PROXY_MODE", "Cloudflare")]);
        let config = parse(&case_insensitive).expect("legacy enum casing should remain accepted");
        assert_eq!(config.server.trust_proxy_mode, TrustProxyMode::Cloudflare);
    }

    #[test]
    fn startup_config_rejects_invalid_security_and_tunable_values() {
        for (name, value) in [
            ("TRUST_PROXY_MODE", "always"),
            ("REQUEST_TIMEOUT_SECONDS", "0"),
            ("DATABASE_ACQUIRE_TIMEOUT_SECONDS", "later"),
            ("RATE_LIMIT_LOGIN_IP", "-1"),
            ("RATE_LIMIT_ACCOUNT_MUTATION", "0"),
            ("RATE_LIMIT_KEY_ROTATION", "0"),
            ("RATE_LIMIT_DEVICE_REVOKE", "-1"),
            ("RATE_LIMIT_DEVICE_RENAME", "0"),
            ("FILE_LIMIT_PER_USER_MB", "0"),
            ("FILE_LIMIT_PER_USER_MB", "5 GB"),
        ] {
            let mut values = required_values();
            values.push((name, value));
            assert!(parse(&values).is_err(), "{name}={value} must fail startup");
        }
    }

    #[test]
    fn production_requires_explicit_pool_size_and_disables_dev_auth_stubs() {
        let mut missing_pool_size = required_values();
        missing_pool_size.push(("NODE_ENV", "production"));
        assert!(parse(&missing_pool_size).is_err());

        let mut dev_stubs = missing_pool_size;
        dev_stubs.push(("DATABASE_MAX_CONNECTIONS", "12"));
        dev_stubs.push(("BITTERY_ENABLE_DEV_AUTH_STUBS", "true"));
        assert!(parse(&dev_stubs).is_err());
    }

    #[test]
    fn a_missing_address_stops_the_start_and_says_what_belongs_there() {
        let mut values = required_values();
        values.retain(|(name, _)| *name != "WEB_APP_URL");

        let error = parse(&values)
            .err()
            .expect("the address is required")
            .to_string();

        assert!(error.contains("WEB_APP_URL") && error.contains("https://bittery.example.com"));
    }

    fn smtp(settings: &[(&'static str, &'static str)]) -> Result<Option<SmtpConfig>, ConfigError> {
        let mut values = required_values();
        values.extend([
            ("NODE_ENV", "production"),
            ("DATABASE_MAX_CONNECTIONS", "5"),
        ]);
        values.extend(settings);
        parse(&values).map(|config| config.smtp)
    }

    const HOST: (&str, &str) = ("SMTP_HOST", "smtp.example.com");
    const FROM: (&str, &str) = ("MAIL_FROM", "Bittery <bittery@example.com>");

    #[test]
    fn mail_needs_a_host_and_a_sender_and_insists_on_tls() {
        assert!(smtp(&[]).unwrap().is_none());
        // Compose passes a setting that nobody made as an empty one.
        assert!(smtp(&[("SMTP_HOST", ""), ("SMTP_PASSWORD", "")])
            .unwrap()
            .is_none());

        let minimal = smtp(&[HOST, FROM]).unwrap().unwrap();
        assert_eq!((minimal.port, minimal.tls), (587, SmtpTls::StartTls));
        assert!(minimal.credentials.is_none());

        for (port, tls) in [
            ("465", SmtpTls::FromTheStart),
            ("25", SmtpTls::StartTls),
            ("2525", SmtpTls::StartTls),
        ] {
            let config = smtp(&[HOST, FROM, ("SMTP_PORT", port)]).unwrap().unwrap();
            assert_eq!(config.tls, tls, "port {port}");
        }
        let plain = smtp(&[HOST, FROM, ("SMTP_TLS", "none")]).unwrap().unwrap();
        assert_eq!(plain.tls, SmtpTls::None);
    }

    #[test]
    fn half_of_the_mail_settings_stop_the_start_without_naming_the_password() {
        const PASSWORD: (&str, &str) = ("SMTP_PASSWORD", "very-secret");
        const USER: (&str, &str) = ("SMTP_USERNAME", "bittery");
        for settings in [
            &[HOST][..],
            &[FROM],
            &[("SMTP_PORT", "465")],
            &[("SMTP_TLS", "none")],
            &[USER, PASSWORD],
            &[HOST, FROM, USER],
            &[HOST, FROM, PASSWORD],
            &[HOST, PASSWORD, ("MAIL_FROM", "nobody")],
            &[HOST, FROM, ("SMTP_PORT", "mail")],
            &[HOST, FROM, ("SMTP_TLS", "maybe")],
        ] {
            let error = smtp(settings).err().expect("half of the settings");
            assert!(!error.to_string().contains("very-secret"));
        }
    }

    #[test]
    fn a_secret_that_somebody_could_guess_is_refused_with_how_to_make_one() {
        let with = |secret: &str| {
            let mut settings = required_values();
            settings.retain(|(name, _)| *name != "JWT_SECRET");
            settings.push(("JWT_SECRET", secret));
            parse(&settings).err().map(|error| error.to_string())
        };
        for short in ["hunter2", &"s".repeat(31), &format!("{:40}", "hunter2")] {
            let error = with(short).expect("it is too short");
            assert!(error.contains("openssl rand -hex 32"), "{error}");
            assert!(!error.contains("hunter2"), "{error}");
        }
        assert_eq!(with(&"s".repeat(32)), None);
    }

    #[test]
    fn a_server_goes_by_its_own_names_only() {
        let config = Config::from_lookup(|name| match name {
            "WEB_APP_URL" => Some("https://Bittery.example.com:443/".to_owned()),
            "CORS_ORIGIN" => Some("https://10.0.0.7:3000, https://vault.lan".to_owned()),
            "DATABASE_URL" => Some("postgres://db/bittery".to_owned()),
            "JWT_SECRET" => Some("s".repeat(40)),
            "BITTERY_DOOR_KEY" => Some(crate::test_support::TEST_DOOR_KEY.to_owned()),
            _ => None,
        });
        let mut server = config.unwrap().server;
        for own in [
            "origin:https://bittery.example.com",
            "origin:https://10.0.0.7:3000",
            "origin:https://vault.lan",
        ] {
            assert!(server.is_called(own), "{own}");
        }
        let key = "ab".repeat(32);
        for other in [
            "origin:http://bittery.example.com",
            "origin:https://bittery.example.com:8443",
            "origin:https://bittery.example.com.evil.example",
            "origin:https://bittery.example.com/",
            "origin:https://BITTERY.example.com",
            "origin:https://localhost.evil.example",
            "origin:null",
            // Others can be on the computer that somebody sits at, and this Server is somewhere else.
            "origin:http://localhost:3000",
            "origin:http://127.0.0.1:0",
            "bittery.example.com",
            "key:",
            &format!("key:{key}"),
        ] {
            assert!(!server.is_called(other), "{other}");
        }
        server.tls_spki_sha256 = Some(key.clone());
        assert!(server.is_called(&format!("key:{key}")));
        assert!(!server.is_called(&format!("key:{}", "cd".repeat(32))));

        // One that nobody else reaches. Desktop calls its own Server by an address without a port.
        server.web_app_url = ADDRESS_ON_THIS_COMPUTER.to_owned();
        for here in ["http://localhost:3000", "http://127.0.0.1:0"] {
            assert!(server.is_called(&format!("origin:{here}")), "{here}");
        }
    }

    #[test]
    fn a_data_folder_gives_what_the_environment_leaves_open() {
        let folder = DataFolder::at("/data");
        let secrets = Secrets {
            jwt_secret: "from-the-folder-".repeat(2),
            door_key: crate::test_support::TEST_DOOR_KEY.to_owned(),
        };
        let with = |values: &[(&str, &str)]| {
            let value = |name: &str| {
                let found = values.iter().find(|(each, _)| *each == name);
                found.map(|(_, value)| (*value).to_owned())
            };
            Config::with_folder(value, &folder, &secrets).unwrap()
        };

        // The image sets these, and somebody who starts it sets nothing.
        let image = [
            ("NODE_ENV", "production"),
            ("DATABASE_MAX_CONNECTIONS", "5"),
            ("WEB_APP_URL", ADDRESS_ON_THIS_COMPUTER),
        ];
        let nothing = with(&image);
        assert_eq!(nothing.auth.jwt_secret, secrets.jwt_secret);
        assert!(nothing
            .server
            .door
            .opens(crate::test_support::TEST_DOOR_KEY));
        assert_eq!(nothing.server.web_app_url, ADDRESS_ON_THIS_COMPUTER);
        assert_eq!(nothing.database.url, postgres::url(&folder));
        assert!(nothing.storage.s3.is_none() && nothing.storage.folder.is_some());

        let own = "own-".repeat(8);
        let named = with(&[
            ("DATABASE_URL", "postgres://elsewhere/bittery"),
            ("JWT_SECRET", &own),
            ("BITTERY_DOOR_KEY", "k7qm-x2pd-9rtw-h4vz-c3nb"),
            ("WEB_APP_URL", "https://bittery.example.com"),
        ]);
        assert_eq!(named.database.url, "postgres://elsewhere/bittery");
        assert_eq!(named.auth.jwt_secret, own);
        assert!(named.server.door.opens("k7qm-x2pd-9rtw-h4vz-c3nb"));
        let files = named.storage.folder.unwrap();
        assert_eq!(files.address, "https://bittery.example.com");
        assert_eq!(files.secret, own);
    }

    #[test]
    fn storage_configuration_is_all_or_nothing() {
        let mut partial = required_values();
        partial.push(("BITTERY_STORAGE_ENDPOINT", "https://storage.example.com"));
        assert!(parse(&partial).is_err());

        let mut complete = required_values();
        complete.extend([
            ("BITTERY_STORAGE_ENDPOINT", "https://storage.example.com"),
            ("BITTERY_STORAGE_BUCKET", "bittery"),
            ("BITTERY_STORAGE_ACCESS_KEY_ID", "access"),
            ("BITTERY_STORAGE_SECRET_ACCESS_KEY", "secret"),
        ]);
        let storage = parse(&complete).unwrap().storage;
        assert!(storage.s3.is_some());
        let address = parse(&complete).unwrap().server.web_app_url;
        assert_eq!(storage.cdn_url, Some(format!("{address}/cdn")));
        complete.push(("BITTERY_STORAGE_CDN_URL", "https://pictures.example.com"));
        let storage = parse(&complete).unwrap().storage;
        assert_eq!(
            storage.cdn_url.as_deref(),
            Some("https://pictures.example.com")
        );
    }
}
