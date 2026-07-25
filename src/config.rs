use std::{env, net::IpAddr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthorizationType {
    Local,
    Ldap,
    Ad,
}

impl AuthorizationType {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        match env_var("AUTHORIZATION_TYPE", "local")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "local" => Ok(Self::Local),
            "ldap" => Ok(Self::Ldap),
            "ad" => Ok(Self::Ad),
            _ => Err("AUTHORIZATION_TYPE must be one of: local, ldap, ad".into()),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Ldap => "ldap",
            Self::Ad => "ad",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub host: IpAddr,
    pub port: u16,
    pub database_url: String,
    pub database_max_connections: u32,
    pub static_dir: String,
    pub files_dir: String,
    pub storage: crate::storage::StorageConfig,
    pub upload_max_size_bytes: usize,
    pub asset_version: String,
    pub asset_cache_max_age_seconds: u64,
    pub file_cache_max_age_seconds: u64,
    pub smtp: Option<crate::state::SmtpConfig>,
    pub registration_enabled: bool,
    pub account_confirmation_required: bool,
    pub share_confirmation_required: bool,
    pub frontend_log_level: String,
    pub anonymous_access_token_ttl_days: i64,
    pub user_session_ttl_days: i64,
    pub authorization_type: AuthorizationType,
    pub ldap: Option<crate::auth::ldap::LdapConfig>,
}

impl Config {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let host = env_var("APP_HOST", "127.0.0.1").parse()?;
        let port = env_var("APP_PORT", "3000").parse()?;
        let database_max_connections = env_var("DATABASE_MAX_CONNECTIONS", "8").parse()?;

        let upload_max_size_mb: usize = env_var("UPLOAD_MAX_SIZE_MB", "20").parse()?;
        let anonymous_access_token_ttl_days =
            env_positive_i64("ANONYMOUS_ACCESS_TOKEN_TTL_DAYS", 7)?;
        let user_session_ttl_days = env_positive_i64("USER_SESSION_TTL_DAYS", 30)?;
        let files_dir = env_var("FILES_DIR", "data/files");
        let storage = match env_var("STORAGE_DRIVER", "local")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "local" => crate::storage::StorageConfig::Local {
                root: files_dir.clone().into(),
            },
            "s3" => crate::storage::StorageConfig::S3 {
                endpoint: env::var("S3_ENDPOINT").ok(),
                region: env_var("S3_REGION", "us-east-1"),
                bucket: required_env("S3_BUCKET")?,
                access_key: required_env("S3_ACCESS_KEY")?,
                secret_key: required_env("S3_SECRET_KEY")?,
                force_path_style: env_bool("S3_FORCE_PATH_STYLE", false)?,
            },
            _ => return Err("STORAGE_DRIVER must be local or s3".into()),
        };

        if upload_max_size_mb == 0 {
            return Err("UPLOAD_MAX_SIZE_MB must be greater than 0".into());
        }

        let authorization_type = AuthorizationType::from_env()?;
        let ldap = match authorization_type {
            AuthorizationType::Local => None,
            AuthorizationType::Ldap | AuthorizationType::Ad => {
                let context = format!("AUTHORIZATION_TYPE={}", authorization_type.as_str());
                let (default_filter, default_username_attribute) = match authorization_type {
                    AuthorizationType::Ldap => ("(uid={username})", "uid"),
                    AuthorizationType::Ad => (
                        "(|(sAMAccountName={username})(userPrincipalName={username}))",
                        "sAMAccountName",
                    ),
                    AuthorizationType::Local => unreachable!(),
                };
                Some(crate::auth::ldap::LdapConfig {
                    url: required_nonempty_env("LDAP_URL", &context)?,
                    starttls: env_bool("LDAP_STARTTLS", false)?,
                    bind_dn: env::var("LDAP_BIND_DN").unwrap_or_default(),
                    bind_password: env::var("LDAP_BIND_PASSWORD").unwrap_or_default(),
                    base_dn: required_nonempty_env("LDAP_BASE_DN", &context)?,
                    user_filter: env_var("LDAP_USER_FILTER", default_filter),
                    username_attribute: env_var(
                        "LDAP_USERNAME_ATTRIBUTE",
                        default_username_attribute,
                    ),
                    email_attribute: env_var("LDAP_EMAIL_ATTRIBUTE", "mail"),
                    display_name_attribute: env_var("LDAP_DISPLAY_NAME_ATTRIBUTE", "displayName"),
                    external_id_attribute: env_var(
                        "LDAP_EXTERNAL_ID_ATTRIBUTE",
                        match authorization_type {
                            AuthorizationType::Ldap => "entryUUID",
                            AuthorizationType::Ad => "objectGUID",
                            AuthorizationType::Local => unreachable!(),
                        },
                    ),
                    organization: env_var("LDAP_ORGANIZATION", "organization"),
                    provider: authorization_type.as_str().to_owned(),
                    email_required: env_bool("LDAP_EMAIL_REQUIRED", true)?,
                    link_existing_by_email: env_bool("LDAP_LINK_EXISTING_BY_EMAIL", false)?,
                    tls_verify: env_bool("LDAP_TLS_VERIFY", true)?,
                    connect_timeout_seconds: env_positive_u64("LDAP_CONNECT_TIMEOUT_SECONDS", 5)?,
                    operation_timeout_seconds: env_positive_u64(
                        "LDAP_OPERATION_TIMEOUT_SECONDS",
                        10,
                    )?,
                })
            }
        };

        let smtp_host = std::env::var("SMTP_HOST")
            .ok()
            .filter(|v| !v.trim().is_empty());
        let smtp = if let Some(host) = smtp_host {
            Some(crate::state::SmtpConfig {
                host,
                port: env_var("SMTP_PORT", "587").parse()?,
                username: std::env::var("SMTP_USERNAME").unwrap_or_default(),
                password: std::env::var("SMTP_PASSWORD").unwrap_or_default(),
                from: std::env::var("SMTP_FROM")
                    .map_err(|_| "SMTP_FROM is required when SMTP_HOST is set")?,
                public_url: std::env::var("PUBLIC_URL")
                    .map_err(|_| "PUBLIC_URL is required when SMTP_HOST is set")?,
            })
        } else {
            None
        };

        Ok(Self {
            host,
            port,
            database_url: env_var("DATABASE_URL", "sqlite:///data/db/rustpad.db?mode=rwc"),
            database_max_connections,
            static_dir: env_var("STATIC_DIR", "static"),
            files_dir,
            storage,
            upload_max_size_bytes: upload_max_size_mb
                .checked_mul(1024 * 1024)
                .ok_or("UPLOAD_MAX_SIZE_MB is too large")?,
            asset_version: env!("CARGO_PKG_VERSION").to_owned(),
            asset_cache_max_age_seconds: env_nonnegative_u64("ASSET_CACHE_MAX_AGE_SECONDS", 600)?,
            file_cache_max_age_seconds: env_nonnegative_u64("FILE_CACHE_MAX_AGE_SECONDS", 600)?,
            smtp,
            registration_enabled: env_bool("REGISTRATION_ENABLED", false)?,
            account_confirmation_required: env_bool("ACCOUNT_CONFIRMATION_REQUIRED", false)?,
            share_confirmation_required: env_bool("SHARE_CONFIRMATION_REQUIRED", false)?,
            frontend_log_level: env_log_level("FRONTEND_LOG_LEVEL", "warn")?,
            anonymous_access_token_ttl_days,
            user_session_ttl_days,
            authorization_type,
            ldap,
        })
    }
}

fn env_var(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_owned())
}

fn env_bool(name: &str, default: bool) -> Result<bool, Box<dyn std::error::Error>> {
    match env::var(name) {
        Ok(value) => match value.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            _ => Err(format!("{name} must be true or false").into()),
        },
        Err(_) => Ok(default),
    }
}

fn env_log_level(name: &str, default: &str) -> Result<String, Box<dyn std::error::Error>> {
    let value = env_var(name, default).trim().to_ascii_lowercase();
    match value.as_str() {
        "off" | "error" | "warn" | "info" | "debug" => Ok(value),
        _ => Err(format!("{name} must be one of: off, error, warn, info, debug").into()),
    }
}

fn env_positive_i64(name: &str, default: i64) -> Result<i64, Box<dyn std::error::Error>> {
    let value: i64 = env_var(name, &default.to_string()).parse()?;
    if value <= 0 {
        return Err(format!("{name} must be greater than 0").into());
    }
    Ok(value)
}

fn env_positive_u64(name: &str, default: u64) -> Result<u64, Box<dyn std::error::Error>> {
    let value: u64 = env_var(name, &default.to_string()).parse()?;
    if value == 0 {
        return Err(format!("{name} must be greater than 0").into());
    }
    Ok(value)
}

fn env_nonnegative_u64(name: &str, default: u64) -> Result<u64, Box<dyn std::error::Error>> {
    Ok(env_var(name, &default.to_string()).parse()?)
}

fn required_env(name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let value = env::var(name).map_err(|_| format!("{name} is required when STORAGE_DRIVER=s3"))?;
    if value.trim().is_empty() {
        return Err(format!("{name} cannot be empty when STORAGE_DRIVER=s3").into());
    }
    Ok(value)
}

fn required_nonempty_env(name: &str, context: &str) -> Result<String, Box<dyn std::error::Error>> {
    let value = env::var(name).map_err(|_| format!("{name} is required when {context}"))?;
    if value.trim().is_empty() {
        return Err(format!("{name} cannot be empty when {context}").into());
    }
    Ok(value)
}
