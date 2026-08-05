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

const CHANNEL_CAPACITY: usize = 256;
const MAX_RATE_LIMIT_ENTRIES: usize = 50_000;

#[derive(Debug)]
struct RateLimitEntry {
    started_at: Instant,
    attempts: u32,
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
    Chat { sender: String, text: String },
    PasswordRequired { except_client_id: Option<String> },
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
    channels: RwLock<HashMap<String, broadcast::Sender<RoomEvent>>>,
    collaborative_documents: RwLock<HashMap<String, Weak<Mutex<CollaborativeDocument>>>>,
    presence: RwLock<HashMap<String, HashMap<u64, PresenceConnection>>>,
    next_connection_id: AtomicU64,
    rate_limits: Mutex<HashMap<String, RateLimitEntry>>,
}

impl AppState {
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
            channels: RwLock::new(HashMap::new()),
            collaborative_documents: RwLock::new(HashMap::new()),
            presence: RwLock::new(HashMap::new()),
            next_connection_id: AtomicU64::new(1),
            rate_limits: Mutex::new(HashMap::new()),
        }
    }
    pub async fn check_rate_limit(
        &self,
        key: String,
        max_attempts: u32,
        window: Duration,
    ) -> Result<(), u64> {
        let now = Instant::now();
        let mut limits = self.rate_limits.lock().await;
        if !limits.contains_key(&key) && limits.len() >= MAX_RATE_LIMIT_ENTRIES {
            limits.retain(|_, entry| now.duration_since(entry.started_at) < entry.window);
            if limits.len() >= MAX_RATE_LIMIT_ENTRIES {
                if let Some(oldest_key) = limits
                    .iter()
                    .min_by_key(|(_, entry)| entry.started_at)
                    .map(|(key, _)| key.clone())
                {
                    limits.remove(&oldest_key);
                }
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
        if entry.attempts >= max_attempts {
            let remaining = entry
                .window
                .saturating_sub(now.duration_since(entry.started_at));
            return Err(remaining.as_secs().max(1));
        }
        entry.attempts += 1;
        Ok(())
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
    pub async fn notify_pad_password_required(
        &self,
        slug: &str,
        except_client_id: Option<String>,
    ) {
        let key = Self::pad_room_key(slug);
        let sender = self.channels.read().await.get(&key).cloned();
        if let Some(sender) = sender {
            let _ = sender.send(RoomEvent::PasswordRequired { except_client_id });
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
