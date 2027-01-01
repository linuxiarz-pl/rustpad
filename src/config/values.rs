/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use std::{collections::HashMap, env, path::Path};

const KNOWN_CONFIG_KEYS: &[&str] = &[
    "APP_HOST",
    "APP_PORT",
    "FILES_PORT",
    "DATABASE_URL",
    "DATABASE_MAX_CONNECTIONS",
    "STATIC_DIR",
    "FILES_DIR",
    "FILES_PUBLIC_URL",
    "STORAGE_DRIVER",
    "UPLOAD_MAX_SIZE_MB",
    "GUEST_UPLOAD_ENABLED",
    "GUEST_UPLOAD_MAX_SIZE_MB",
    "ACCOUNT_STORAGE_LIMIT_MB",
    "UNOWNED_STORAGE_LIMIT_MB",
    "GUEST_UPLOAD_LIMIT_MB_PER_DAY",
    "REGISTRATION_LIMIT_PER_HOUR",
    "ASSET_CACHE_MAX_AGE_SECONDS",
    "HTTP_COMPRESSION",
    "FILE_CACHE_MAX_AGE_SECONDS",
    "REGISTRATION_ENABLED",
    "ACCOUNT_CONFIRMATION_REQUIRED",
    "SHARE_CONFIRMATION_REQUIRED",
    "FRONTEND_LOG_LEVEL",
    "ANONYMOUS_ACCESS_TOKEN_TTL_DAYS",
    "USER_SESSION_TTL_DAYS",
    "UNCONFIRMED_ACCOUNT_TTL_DAYS",
    "AUTHORIZATION_TYPE",
    "S3_ENDPOINT",
    "S3_REGION",
    "S3_BUCKET",
    "S3_ACCESS_KEY",
    "S3_SECRET_KEY",
    "S3_FORCE_PATH_STYLE",
    "SMTP_HOST",
    "SMTP_PORT",
    "SMTP_SECURITY",
    "SMTP_USERNAME",
    "SMTP_PASSWORD",
    "SMTP_FROM",
    "PUBLIC_URL",
    "TRUSTED_PROXIES",
    "CLIENT_IP_HEADER",
    "LIMIT_EXEMPT_ADDRESSES",
    "CREATE_LIMIT_PER_HOUR",
    "MAIL_LIMIT_PER_HOUR",
    "WEBSOCKET_MAX_CONNECTIONS",
    "WEBSOCKET_MAX_CONNECTIONS_PER_CLIENT",
    "HISTORY_MERGE_SECONDS",
    "HISTORY_RETENTION_DAYS",
    "NOTE_TRANSFER_TTL_DAYS",
    "USER_SESSION_MAX_DAYS",
    "LDAP_URL",
    "LDAP_STARTTLS",
    "LDAP_BIND_DN",
    "LDAP_BIND_PASSWORD",
    "LDAP_BASE_DN",
    "LDAP_USER_FILTER",
    "LDAP_USERNAME_ATTRIBUTE",
    "LDAP_EMAIL_ATTRIBUTE",
    "LDAP_DISPLAY_NAME_ATTRIBUTE",
    "LDAP_EXTERNAL_ID_ATTRIBUTE",
    "LDAP_ORGANIZATION",
    "LDAP_EMAIL_REQUIRED",
    "LDAP_LINK_EXISTING_BY_EMAIL",
    "LDAP_TLS_VERIFY",
    "LDAP_CONNECT_TIMEOUT_SECONDS",
    "LDAP_OPERATION_TIMEOUT_SECONDS",
];

#[derive(Default)]
pub(super) struct ConfigValues {
    file: HashMap<String, String>,
}

impl ConfigValues {
    pub(super) fn load(path: Option<&Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let Some(path) = path else {
            return Ok(Self::default());
        };
        let content = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read config file {}: {error}", path.display()))?;
        let file = parse_yaml_config(&content)
            .map_err(|error| format!("invalid YAML in {}: {error}", path.display()))?;
        for key in file.keys() {
            if !KNOWN_CONFIG_KEYS.contains(&key.as_str()) {
                return Err(format!("unknown configuration key: {key}").into());
            }
        }
        Ok(Self { file })
    }

    pub(super) fn get(&self, name: &str, default: &str) -> String {
        env::var(name)
            .ok()
            .or_else(|| self.file.get(name).cloned())
            .unwrap_or_else(|| default.to_owned())
    }

    pub(super) fn optional(&self, name: &str) -> Option<String> {
        env::var(name)
            .ok()
            .or_else(|| self.file.get(name).cloned())
            .filter(|value| !value.trim().is_empty())
    }

    pub(super) fn required(
        &self,
        name: &str,
        context: &str,
    ) -> Result<String, Box<dyn std::error::Error>> {
        self.optional(name)
            .ok_or_else(|| format!("{name} is required when {context}").into())
    }

    pub(super) fn bool(
        &self,
        name: &str,
        default: bool,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        match self
            .get(name, if default { "true" } else { "false" })
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            _ => Err(format!("{name} must be true or false").into()),
        }
    }

    pub(super) fn log_level(
        &self,
        name: &str,
        default: &str,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let value = self.get(name, default).trim().to_ascii_lowercase();
        match value.as_str() {
            "off" | "error" | "warn" | "info" | "debug" => Ok(value),
            _ => Err(format!("{name} must be one of: off, error, warn, info, debug").into()),
        }
    }

    pub(super) fn positive_i64(
        &self,
        name: &str,
        default: i64,
    ) -> Result<i64, Box<dyn std::error::Error>> {
        let value: i64 = self
            .get(name, &default.to_string())
            .parse()
            .map_err(|_| format!("{name} must be an integer"))?;
        if value <= 0 {
            return Err(format!("{name} must be greater than 0").into());
        }
        Ok(value)
    }

    pub(super) fn positive_u64(
        &self,
        name: &str,
        default: u64,
    ) -> Result<u64, Box<dyn std::error::Error>> {
        let value: u64 = self
            .get(name, &default.to_string())
            .parse()
            .map_err(|_| format!("{name} must be a non-negative integer"))?;
        if value == 0 {
            return Err(format!("{name} must be greater than 0").into());
        }
        Ok(value)
    }

    pub(super) fn positive_u32(
        &self,
        name: &str,
        default: u32,
    ) -> Result<u32, Box<dyn std::error::Error>> {
        u32::try_from(self.positive_u64(name, default.into())?)
            .map_err(|_| format!("{name} is too large").into())
    }

    /// A limit in megabytes, returned in bytes, where 0 means no limit.
    pub(super) fn optional_megabytes(
        &self,
        name: &str,
        default_bytes: i64,
    ) -> Result<i64, Box<dyn std::error::Error>> {
        const MEGABYTE: i64 = 1024 * 1024;
        let value = self.nonnegative_u64(name, (default_bytes / MEGABYTE) as u64)?;
        i64::try_from(value)
            .ok()
            .and_then(|value| value.checked_mul(MEGABYTE))
            .ok_or_else(|| format!("{name} is too large").into())
    }

    /// A number of days or seconds where 0 switches the feature off.
    pub(super) fn optional_duration(
        &self,
        name: &str,
        default: i64,
    ) -> Result<i64, Box<dyn std::error::Error>> {
        let value = self.nonnegative_u64(name, default as u64)?;
        u32::try_from(value)
            .map(i64::from)
            .map_err(|_| format!("{name} is too large").into())
    }

    pub(super) fn nonnegative_u64(
        &self,
        name: &str,
        default: u64,
    ) -> Result<u64, Box<dyn std::error::Error>> {
        self.get(name, &default.to_string())
            .parse()
            .map_err(|_| format!("{name} must be a non-negative integer").into())
    }
}

fn parse_yaml_config(content: &str) -> Result<HashMap<String, String>, String> {
    let mut output = HashMap::new();
    let mut sections: Vec<(usize, String)> = Vec::new();

    for (index, original) in content.lines().enumerate() {
        let line_number = index + 1;
        if original.contains('\t') {
            return Err(format!(
                "line {line_number}: tabs are not allowed for indentation"
            ));
        }
        let without_comment = strip_yaml_comment(original);
        if without_comment.trim().is_empty() || without_comment.trim() == "---" {
            continue;
        }
        let indent = without_comment.len() - without_comment.trim_start().len();
        let line = without_comment.trim();
        let (raw_key, raw_value) = line
            .split_once(':')
            .ok_or_else(|| format!("line {line_number}: expected key: value"))?;
        let key = raw_key.trim();
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(format!("line {line_number}: invalid key {key:?}"));
        }
        while sections
            .last()
            .is_some_and(|(section_indent, _)| *section_indent >= indent)
        {
            sections.pop();
        }
        let normalized = key.to_ascii_uppercase().replace('-', "_");
        let value = raw_value.trim();
        if value.is_empty() {
            sections.push((indent, normalized));
            continue;
        }
        if matches!(
            value.chars().next(),
            Some('[' | '{' | '|' | '>' | '&' | '*' | '!')
        ) {
            return Err(format!(
                "line {line_number}: only scalar values and nested mappings are supported"
            ));
        }
        let mut path: Vec<&str> = sections.iter().map(|(_, key)| key.as_str()).collect();
        path.push(&normalized);
        let full_key = path.join("_");
        let parsed_value =
            parse_yaml_scalar(value).map_err(|error| format!("line {line_number}: {error}"))?;
        if output.insert(full_key.clone(), parsed_value).is_some() {
            return Err(format!("line {line_number}: duplicate key {full_key}"));
        }
    }
    Ok(output)
}

fn strip_yaml_comment(line: &str) -> &str {
    let mut single = false;
    let mut double = false;
    let mut escaped = false;
    for (index, character) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match character {
            '\\' if double => escaped = true,
            '\'' if !double => single = !single,
            '"' if !single => double = !double,
            '#' if !single && !double => return &line[..index],
            _ => {}
        }
    }
    line
}

fn parse_yaml_scalar(value: &str) -> Result<String, String> {
    if value.starts_with('"') {
        if !value.ends_with('"') || value.len() < 2 {
            return Err("unterminated double-quoted value".to_owned());
        }
        return serde_json::from_str::<String>(value)
            .map_err(|error| format!("invalid double-quoted value: {error}"));
    }
    if value.starts_with('\'') {
        if !value.ends_with('\'') || value.len() < 2 {
            return Err("unterminated single-quoted value".to_owned());
        }
        return Ok(value[1..value.len() - 1].replace("''", "'"));
    }
    if value.eq_ignore_ascii_case("null") || value == "~" {
        return Ok(String::new());
    }
    Ok(value.to_owned())
}
