/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use crate::{collab::CollaborativeDocument, database::Database};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{
        Arc, Weak,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, RwLock, broadcast};

/// Wrong passwords per note or workspace in 15 minutes from one exempt address.
const EXEMPT_RESOURCE_PASSWORD_ATTEMPTS: u32 = 100;
const CHANNEL_CAPACITY: usize = 256;
const MAX_RATE_LIMIT_ENTRIES: usize = 50_000;

#[derive(Debug)]
struct RateLimitEntry {
    started_at: Instant,
    attempts: u64,
    window: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpSecurity {
    None,
    StartTls,
    Tls,
}

#[derive(Debug, Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub security: SmtpSecurity,
    pub username: String,
    pub password: String,
    pub from: String,
    pub public_url: String,
}

#[derive(Debug, Clone)]
pub struct NoteUpdate {
    pub base_revision_id: i64,
    pub revision_id: i64,
    pub updated_at: String,
    pub author: Option<String>,
    pub client_id: String,
    pub update_id: u64,
    pub operation: crate::collab::TextOperation,
    pub owner_replacements: Vec<crate::collab::OwnerReplacement>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PresenceUser {
    pub name: String,
    pub compact_name: String,
    pub color: Option<String>,
}

fn password_check_threads() -> usize {
    std::thread::available_parallelism()
        .map_or(2, |threads| threads.get())
        .clamp(2, 8)
}

fn compact_presence_name(name: &str) -> String {
    let trimmed = name.trim();
    let Some((first, rest)) = trimmed.split_once('.') else {
        return trimmed.to_string();
    };
    if first.is_empty() || rest.is_empty() {
        return trimmed.to_string();
    }
    let Some(initial) = first.chars().next() else {
        return trimmed.to_string();
    };
    format!("{initial}.{rest}")
}

fn workspace_password_event_channel(
    channel_key: &str,
    workspace_key: &str,
    note_prefix: &str,
) -> bool {
    channel_key == workspace_key || channel_key.starts_with(note_prefix)
}

#[derive(Debug, Clone)]
struct PresenceConnection {
    identity: String,
    user: PresenceUser,
}

#[derive(Debug, Clone)]
pub enum RoomEvent {
    Document(NoteUpdate),
    Presence(Vec<PresenceUser>),
    Chat {
        sender: String,
        text: String,
    },
    PasswordRequired {
        except_client_id: Option<String>,
    },
    /// The document no longer exists under this address.
    Closed,
}

/// Operator-tunable protections. Tests and embedders get the documented defaults.
#[derive(Debug, Clone)]
pub struct SecuritySettings {
    pub proxies: crate::security::proxy::ProxySettings,
    pub create_limit_per_hour: u32,
    pub mail_limit_per_hour: u32,
    pub websocket_max_connections: u32,
    pub websocket_max_connections_per_client: u32,
    /// Saves by one author within this time are kept as one history entry; 0 disables it.
    pub history_merge_seconds: i64,
    /// 0 keeps the complete history.
    pub history_retention_days: i64,
    pub note_transfer_ttl_days: i64,
    pub user_session_max_days: i64,
    pub storage: crate::db::StorageLimits,
    /// Bytes per address in 24 hours, for guests and for notes without an owner; 0 disables it.
    pub guest_upload_bytes_per_day: u64,
    /// Registrations and hits on registered nicknames per address; 0 disables it.
    pub registration_limit_per_hour: u32,
}

impl Default for SecuritySettings {
    fn default() -> Self {
        Self {
            proxies: Default::default(),
            create_limit_per_hour: 120,
            mail_limit_per_hour: 100,
            websocket_max_connections: 5_000,
            websocket_max_connections_per_client: 200,
            history_merge_seconds: 10,
            history_retention_days: 0,
            note_transfer_ttl_days: 14,
            user_session_max_days: 30,
            storage: crate::db::StorageLimits {
                account: 1024 * 1024 * 1024,
                unowned: 1024 * 1024 * 1024,
            },
            guest_upload_bytes_per_day: 100 * 1024 * 1024,
            registration_limit_per_hour: 30,
        }
    }
}

/// Releases its connection slot when the socket task ends.
#[derive(Debug)]
pub struct ConnectionSlot {
    slots: Arc<std::sync::Mutex<HashMap<String, u32>>>,
    client_key: String,
}

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        let mut slots = self.slots.lock().expect("connection slots");
        if let Some(count) = slots.get_mut(&self.client_key) {
            *count -= 1;
            if *count == 0 {
                slots.remove(&self.client_key);
            }
        }
    }
}

#[derive(Debug)]
pub struct AppState {
    pub db: Database,
    pub asset_version: String,
    pub storage: crate::storage::Storage,
    pub upload_max_size_bytes: usize,
    pub guest_upload_enabled: bool,
    pub guest_upload_max_size_bytes: usize,
    pub file_cache_max_age_seconds: u64,
    pub files_public_url: Option<String>,
    pub smtp: Option<SmtpConfig>,
    pub registration_enabled: bool,
    pub account_confirmation_required: bool,
    pub share_confirmation_required: bool,
    pub frontend_log_level: String,
    pub anonymous_access_token_ttl_days: i64,
    pub user_session_ttl_days: i64,
    pub unconfirmed_account_ttl_days: i64,
    pub ldap: Option<crate::auth::ldap::LdapConfig>,
    pub settings: SecuritySettings,
    connection_slots: Arc<std::sync::Mutex<HashMap<String, u32>>>,
    password_checks: Arc<tokio::sync::Semaphore>,
    channels: RwLock<HashMap<String, broadcast::Sender<RoomEvent>>>,
    collaborative_documents: RwLock<HashMap<String, Weak<Mutex<CollaborativeDocument>>>>,
    presence: RwLock<HashMap<String, HashMap<u64, PresenceConnection>>>,
    next_connection_id: AtomicU64,
    rate_limits: Mutex<HashMap<String, RateLimitEntry>>,
}

impl AppState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        db: Database,
        asset_version: String,
        storage: crate::storage::Storage,
        upload_max_size_bytes: usize,
        guest_upload_enabled: bool,
        guest_upload_max_size_bytes: usize,
        file_cache_max_age_seconds: u64,
        files_public_url: Option<String>,
        smtp: Option<SmtpConfig>,
        registration_enabled: bool,
        account_confirmation_required: bool,
        share_confirmation_required: bool,
        frontend_log_level: String,
        anonymous_access_token_ttl_days: i64,
        user_session_ttl_days: i64,
        unconfirmed_account_ttl_days: i64,
        ldap: Option<crate::auth::ldap::LdapConfig>,
    ) -> Self {
        Self {
            db,
            asset_version,
            storage,
            upload_max_size_bytes,
            guest_upload_enabled,
            guest_upload_max_size_bytes,
            file_cache_max_age_seconds,
            files_public_url,
            smtp,
            registration_enabled,
            account_confirmation_required,
            share_confirmation_required,
            frontend_log_level,
            anonymous_access_token_ttl_days,
            user_session_ttl_days,
            unconfirmed_account_ttl_days,
            ldap,
            settings: SecuritySettings::default(),
            connection_slots: Arc::default(),
            password_checks: Arc::new(tokio::sync::Semaphore::new(password_check_threads())),
            channels: RwLock::new(HashMap::new()),
            collaborative_documents: RwLock::new(HashMap::new()),
            presence: RwLock::new(HashMap::new()),
            next_connection_id: AtomicU64::new(1),
            rate_limits: Mutex::new(HashMap::new()),
        }
    }

    /// Reserves a WebSocket connection slot, or returns None when the client or
    /// the server already has too many open connections.
    pub fn open_connection(&self, client_key: &str) -> Option<ConnectionSlot> {
        let per_client = crate::security::client_limit(
            client_key,
            self.settings.websocket_max_connections_per_client,
        );
        let mut slots = self.connection_slots.lock().expect("connection slots");
        let total = slots.values().map(|count| u64::from(*count)).sum::<u64>();
        let current = slots.get(client_key).copied().unwrap_or(0);
        if total >= u64::from(self.settings.websocket_max_connections) || current >= per_client {
            return None;
        }
        slots.insert(client_key.to_owned(), current + 1);
        Some(ConnectionSlot {
            slots: self.connection_slots.clone(),
            client_key: client_key.to_owned(),
        })
    }

    /// Runs password hashing outside the async workers and limits how many
    /// hashes are computed at once.
    pub async fn password_work<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> T {
        let _permit = self
            .password_checks
            .acquire()
            .await
            .expect("password semaphore is never closed");
        tokio::task::spawn_blocking(work)
            .await
            .expect("password hashing does not panic")
    }

    /// Checks an Argon2 hash; a missing hash or password never matches.
    pub async fn verify_password(&self, hash: Option<&str>, password: Option<&str>) -> bool {
        let (Some(hash), Some(password)) = (hash, password.filter(|value| !value.is_empty()))
        else {
            return false;
        };
        let (hash, password) = (hash.to_owned(), password.to_owned());
        self.password_work(move || crate::db::password_matches(&hash, &password))
            .await
    }

    /// Verifies a workspace or note password within the per-client limits.
    /// Returns the remaining lockout in seconds when the limits are used up.
    pub async fn verify_resource_password(
        &self,
        client_key: &str,
        kind: &str,
        slug: &str,
        password_hash: &str,
        password: &str,
    ) -> Result<bool, u64> {
        let window = Duration::from_secs(15 * 60);
        let client_limit_key = format!("resource-password-client:{client_key}");
        let limit_key = format!("resource-password:{client_key}:{kind}:{slug}");
        // People behind an exempt address share this limit, so it is higher, but
        // one resource's password still cannot be guessed without end.
        let exempt = crate::security::is_exempt(client_key);
        let resource_limit = if exempt {
            EXEMPT_RESOURCE_PASSWORD_ATTEMPTS
        } else {
            crate::security::client_limit(client_key, 10)
        };
        let client_limit = crate::security::client_limit(client_key, 50);
        for (key, limit) in [
            (&client_limit_key, client_limit),
            (&limit_key, resource_limit),
        ] {
            self.check_rate_limit(key.clone(), limit, window).await?;
        }
        let password_ok = self
            .verify_password(Some(password_hash), Some(password))
            .await;
        if password_ok {
            if exempt {
                // A colleague's correct password must not forgive wrong ones.
                self.refund_rate_limit(&limit_key).await;
            } else {
                self.clear_rate_limit(&limit_key).await;
            }
            self.refund_rate_limit(&client_limit_key).await;
        }
        Ok(password_ok)
    }

    pub async fn check_rate_limit(
        &self,
        key: String,
        max_attempts: u32,
        window: Duration,
    ) -> Result<(), u64> {
        self.use_rate_limit(key, 1, max_attempts.into(), window)
            .await
    }

    /// Takes `amount` (attempts or bytes) from a limit, or nothing when less is left.
    /// Returns the seconds until the limit starts anew.
    pub async fn use_rate_limit(
        &self,
        key: String,
        amount: u64,
        maximum: u64,
        window: Duration,
    ) -> Result<(), u64> {
        let now = Instant::now();
        let mut limits = self.rate_limits.lock().await;
        if !limits.contains_key(&key) && limits.len() >= MAX_RATE_LIMIT_ENTRIES {
            limits.retain(|_, entry| now.duration_since(entry.started_at) < entry.window);
            if limits.len() >= MAX_RATE_LIMIT_ENTRIES
                && let Some(oldest_key) = limits
                    .iter()
                    .min_by_key(|(_, entry)| entry.started_at)
                    .map(|(key, _)| key.clone())
            {
                limits.remove(&oldest_key);
            }
        }
        let entry = limits.entry(key).or_insert(RateLimitEntry {
            started_at: now,
            attempts: 0,
            window,
        });
        if now.duration_since(entry.started_at) >= entry.window {
            entry.started_at = now;
            entry.attempts = 0;
        }
        entry.window = window;
        if entry.attempts.saturating_add(amount) > maximum {
            let remaining = entry
                .window
                .saturating_sub(now.duration_since(entry.started_at));
            return Err(remaining.as_secs().max(1));
        }
        entry.attempts += amount;
        Ok(())
    }

    /// Whether an unexpired entry exists, without counting an attempt.
    pub async fn has_rate_limit_entry(&self, key: &str) -> bool {
        let limits = self.rate_limits.lock().await;
        limits
            .get(key)
            .is_some_and(|entry| entry.started_at.elapsed() < entry.window)
    }

    /// Takes back one counted attempt, for limits that should count failures only.
    pub async fn refund_rate_limit(&self, key: &str) {
        self.return_rate_limit(key, 1).await;
    }

    pub async fn return_rate_limit(&self, key: &str, amount: u64) {
        if let Some(entry) = self.rate_limits.lock().await.get_mut(key) {
            entry.attempts = entry.attempts.saturating_sub(amount);
        }
    }

    pub async fn clear_rate_limit(&self, key: &str) {
        self.rate_limits.lock().await.remove(key);
    }

    pub async fn collaborative_document(
        &self,
        key: &str,
        content: String,
        owner_map: String,
        revision_id: i64,
    ) -> Arc<Mutex<CollaborativeDocument>> {
        if let Some(document) = self
            .collaborative_documents
            .read()
            .await
            .get(key)
            .and_then(|document| document.upgrade())
        {
            return document;
        }

        let mut documents = self.collaborative_documents.write().await;
        if let Some(document) = documents.get(key).and_then(|document| document.upgrade()) {
            return document;
        }
        documents.retain(|_, document| document.strong_count() > 0);

        let document = Arc::new(Mutex::new(CollaborativeDocument::new(
            content,
            owner_map,
            revision_id,
        )));
        documents.insert(key.to_owned(), Arc::downgrade(&document));
        document
    }

    async fn channel_for_key(&self, key: String) -> broadcast::Sender<RoomEvent> {
        if let Some(sender) = self.channels.read().await.get(&key) {
            return sender.clone();
        }
        let mut channels = self.channels.write().await;
        channels
            .entry(key)
            .or_insert_with(|| broadcast::channel(CHANNEL_CAPACITY).0)
            .clone()
    }
    pub fn note_room_key(workspace_slug: &str, note_slug: &str) -> String {
        format!("workspace:{workspace_slug}/{note_slug}")
    }
    pub fn workspace_room_key(workspace_slug: &str) -> String {
        format!("workspace:{workspace_slug}")
    }
    pub fn pad_room_key(slug: &str) -> String {
        format!("pad:{slug}")
    }
    pub async fn workspace_channel(&self, workspace_slug: &str) -> broadcast::Sender<RoomEvent> {
        self.channel_for_key(Self::workspace_room_key(workspace_slug))
            .await
    }
    pub async fn note_channel(
        &self,
        workspace_slug: &str,
        note_slug: &str,
    ) -> broadcast::Sender<RoomEvent> {
        self.channel_for_key(Self::note_room_key(workspace_slug, note_slug))
            .await
    }
    pub async fn pad_channel(&self, slug: &str) -> broadcast::Sender<RoomEvent> {
        self.channel_for_key(Self::pad_room_key(slug)).await
    }
    pub async fn notify_pad_password_required(&self, slug: &str, except_client_id: Option<String>) {
        let key = Self::pad_room_key(slug);
        let sender = self.channels.read().await.get(&key).cloned();
        if let Some(sender) = sender {
            let _ = sender.send(RoomEvent::PasswordRequired { except_client_id });
        }
    }
    /// Ends open editor connections of a note that was moved or deleted.
    pub async fn close_note_room(&self, workspace_slug: &str, note_slug: &str) {
        let key = Self::note_room_key(workspace_slug, note_slug);
        let sender = self.channels.read().await.get(&key).cloned();
        if let Some(sender) = sender {
            let _ = sender.send(RoomEvent::Closed);
        }
    }
    pub async fn notify_workspace_password_required(
        &self,
        workspace_slug: &str,
        except_client_id: Option<String>,
    ) {
        let workspace_key = Self::workspace_room_key(workspace_slug);
        let prefix = format!("workspace:{workspace_slug}/");
        let senders = self
            .channels
            .read()
            .await
            .iter()
            .filter(|(key, _)| {
                workspace_password_event_channel(key.as_str(), &workspace_key, &prefix)
            })
            .map(|(_, sender)| sender.clone())
            .collect::<Vec<_>>();
        for sender in senders {
            let _ = sender.send(RoomEvent::PasswordRequired {
                except_client_id: except_client_id.clone(),
            });
        }
    }
    pub async fn join_room(
        &self,
        key: &str,
        nickname: String,
        color: Option<String>,
        identity: Option<String>,
    ) -> (u64, Vec<PresenceUser>) {
        let id = self.next_connection_id.fetch_add(1, Ordering::Relaxed);
        let identity = identity.unwrap_or_else(|| format!("connection:{id}"));
        let mut presence = self.presence.write().await;
        let room = presence.entry(key.to_owned()).or_default();
        room.insert(
            id,
            PresenceConnection {
                identity,
                user: PresenceUser {
                    compact_name: compact_presence_name(&nickname),
                    name: nickname,
                    color,
                },
            },
        );
        (id, sorted_users(room))
    }
    pub async fn update_room_color(
        &self,
        key: &str,
        id: u64,
        color: Option<String>,
    ) -> Vec<PresenceUser> {
        let mut presence = self.presence.write().await;
        if let Some(room) = presence.get_mut(key) {
            if let Some(identity) = room.get(&id).map(|connection| connection.identity.clone()) {
                for connection in room.values_mut() {
                    if connection.identity == identity {
                        connection.user.color = color.clone();
                    }
                }
            }
            sorted_users(room)
        } else {
            Vec::new()
        }
    }
    pub async fn leave_room(&self, key: &str, id: u64) -> Vec<PresenceUser> {
        let mut presence = self.presence.write().await;
        if let Some(room) = presence.get_mut(key) {
            room.remove(&id);
            let users = sorted_users(room);
            let empty = room.is_empty();
            if empty {
                presence.remove(key);
            }
            users
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
#[path = "tests/state.rs"]
mod tests;

fn sorted_users(room: &HashMap<u64, PresenceConnection>) -> Vec<PresenceUser> {
    let mut by_identity: HashMap<&str, PresenceUser> = HashMap::new();
    for connection in room.values() {
        by_identity
            .entry(&connection.identity)
            .or_insert_with(|| connection.user.clone());
    }
    let mut users: Vec<PresenceUser> = by_identity.into_values().collect();
    users.sort_by_key(|value| value.name.to_lowercase());
    users
}

pub type SharedState = Arc<AppState>;
