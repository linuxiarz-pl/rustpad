use std::{env, net::IpAddr};

#[derive(Debug, Clone)]
pub struct Config {
    pub host: IpAddr,
    pub port: u16,
    pub database_url: String,
    pub database_max_connections: u32,
    pub static_dir: String,
    pub files_dir: String,
    pub upload_max_size_bytes: usize,
    pub asset_version: String,
    pub smtp: Option<crate::state::SmtpConfig>,
    pub registration_enabled: bool,
    pub account_confirmation_required: bool,
    pub frontend_log_level: String,
}

impl Config {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let host = env_var("APP_HOST", "127.0.0.1").parse()?;
        let port = env_var("APP_PORT", "3000").parse()?;
        let database_max_connections =
            env_var("DATABASE_MAX_CONNECTIONS", "8").parse()?;

        let upload_max_size_mb: usize =
            env_var("UPLOAD_MAX_SIZE_MB", "20").parse()?;

        if upload_max_size_mb == 0 {
            return Err("UPLOAD_MAX_SIZE_MB must be greater than 0".into());
        }

        let smtp_host = std::env::var("SMTP_HOST").ok().filter(|v| !v.trim().is_empty());
        let smtp = if let Some(host) = smtp_host {
            Some(crate::state::SmtpConfig {
                host,
                port: env_var("SMTP_PORT", "587").parse()?,
                username: std::env::var("SMTP_USERNAME").unwrap_or_default(),
                password: std::env::var("SMTP_PASSWORD").unwrap_or_default(),
                from: std::env::var("SMTP_FROM").map_err(|_| "SMTP_FROM is required when SMTP_HOST is set")?,
                public_url: std::env::var("PUBLIC_URL").map_err(|_| "PUBLIC_URL is required when SMTP_HOST is set")?,
            })
        } else { None };

        Ok(Self {
            host,
            port,
            database_url: env_var(
                "DATABASE_URL",
                "sqlite:///data/db/rustpad.db?mode=rwc",
            ),
            database_max_connections,
            static_dir: env_var("STATIC_DIR", "static"),
            files_dir: env_var("FILES_DIR", "data/files"),
            upload_max_size_bytes: upload_max_size_mb
                .checked_mul(1024 * 1024)
                .ok_or("UPLOAD_MAX_SIZE_MB is too large")?,
            asset_version: env!("CARGO_PKG_VERSION").to_owned(),
            smtp,
            registration_enabled: env_bool("REGISTRATION_ENABLED", false)?,
            account_confirmation_required: env_bool("ACCOUNT_CONFIRMATION_REQUIRED", false)?,
            frontend_log_level: env_log_level("FRONTEND_LOG_LEVEL", "warn")?,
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
