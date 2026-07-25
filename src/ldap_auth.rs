use ldap3::{LdapConnAsync, LdapConnSettings, Scope, SearchEntry};

#[derive(Debug, Clone)]
pub struct LdapConfig {
    pub url: String,
    pub starttls: bool,
    pub bind_dn: String,
    pub bind_password: String,
    pub base_dn: String,
    pub user_filter: String,
    pub username_attribute: String,
    pub email_attribute: String,
    pub display_name_attribute: String,
    pub organization: String,
}

#[derive(Debug, Clone)]
pub struct LdapIdentity {
    pub username: String,
    pub email: String,
    pub nickname: String,
}

pub async fn authenticate(
    config: &LdapConfig,
    login: &str,
    password: &str,
) -> Result<Option<LdapIdentity>, String> {
    if login.trim().is_empty() || password.is_empty() {
        return Ok(None);
    }

    let settings = LdapConnSettings::new().set_starttls(config.starttls);
    let (connection, mut ldap) = LdapConnAsync::with_settings(settings, &config.url)
        .await
        .map_err(|error| format!("LDAP connection failed: {error}"))?;
    ldap3::drive!(connection);

    if !config.bind_dn.trim().is_empty() {
        let result = ldap
            .simple_bind(&config.bind_dn, &config.bind_password)
            .await
            .map_err(|error| format!("LDAP service bind failed: {error}"))?;
        result
            .success()
            .map_err(|error| format!("LDAP service bind rejected: {error}"))?;
    }

    let escaped = escape_filter(login.trim());
    let filter = config.user_filter.replace("{username}", &escaped);
    let attributes = vec![
        config.username_attribute.as_str(),
        config.email_attribute.as_str(),
        config.display_name_attribute.as_str(),
    ];
    let (mut entries, _) = ldap
        .search(&config.base_dn, Scope::Subtree, &filter, attributes.clone())
        .await
        .map_err(|error| format!("LDAP search failed: {error}"))?
        .success()
        .map_err(|error| format!("LDAP search rejected: {error}"))?;

    // Allow users to sign in with their directory e-mail even when the configured
    // primary filter searches by uid/sAMAccountName only.
    if entries.is_empty() && login.trim().contains('@') {
        let email_filter = format!("({}={})", config.email_attribute, escaped);
        let (email_entries, _) = ldap
            .search(&config.base_dn, Scope::Subtree, &email_filter, attributes)
            .await
            .map_err(|error| format!("LDAP e-mail search failed: {error}"))?
            .success()
            .map_err(|error| format!("LDAP e-mail search rejected: {error}"))?;
        entries = email_entries;
    }

    if entries.len() != 1 {
        let _ = ldap.unbind().await;
        return Ok(None);
    }

    let entry = SearchEntry::construct(entries.into_iter().next().unwrap());
    let user_dn = entry.dn.clone();
    let username = first_attr(&entry, &config.username_attribute)
        .unwrap_or_else(|| login.trim().to_owned());
    let email = first_attr(&entry, &config.email_attribute)
        .filter(|value| value.contains('@'))
        .unwrap_or_else(|| format!("{}@ldap.local", safe_identifier(&username)));
    let display_name = first_attr(&entry, &config.display_name_attribute)
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| username.clone());

    let result = ldap
        .simple_bind(&user_dn, password)
        .await
        .map_err(|error| format!("LDAP user bind failed: {error}"))?;
    if result.success().is_err() {
        let _ = ldap.unbind().await;
        return Ok(None);
    }
    let _ = ldap.unbind().await;

    let organization = config.organization.trim();
    let nickname = if organization.is_empty() {
        display_name
    } else {
        format!("{organization}/{display_name}")
    };

    Ok(Some(LdapIdentity {
        username,
        email,
        nickname,
    }))
}

fn first_attr(entry: &SearchEntry, name: &str) -> Option<String> {
    entry.attrs.get(name).and_then(|values| values.first()).cloned()
}

fn safe_identifier(value: &str) -> String {
    let result: String = value
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') { ch } else { '_' })
        .collect();
    if result.is_empty() { "user".into() } else { result }
}

fn escape_filter(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'*' => result.push_str("\\2a"),
            b'(' => result.push_str("\\28"),
            b')' => result.push_str("\\29"),
            b'\\' => result.push_str("\\5c"),
            0 => result.push_str("\\00"),
            value if value < 0x20 || value >= 0x7f => result.push_str(&format!("\\{value:02x}")),
            value => result.push(value as char),
        }
    }
    result
}
