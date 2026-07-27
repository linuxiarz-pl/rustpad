#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientMessage {
    Authenticate {
        password: Option<String>,
        access_token: Option<String>,
        nickname: Option<String>,
        session_token: Option<String>,
        guest_id: Option<String>,
        color: Option<String>,
    },
    Update {
        content: String,
        owner_map: Option<String>,
    },
    Ping {
        nonce: u64,
    },
    Chat {
        text: String,
    },
    SetColor {
        color: Option<String>,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ServerMessage {
    Authenticated {
        workspace_title: String,
        note_title: String,
        content: String,
        owner_map: String,
        access_level: String,
    },
    Document {
        content: String,
        revision_id: i64,
        updated_at: String,
        author: Option<String>,
        owner_map: String,
    },
    Presence {
        users: Vec<PresenceUser>,
    },
    Chat {
        sender: String,
        text: String,
    },
    Pong {
        nonce: u64,
    },
    Error {
        message: String,
    },
}
