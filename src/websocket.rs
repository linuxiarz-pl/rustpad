use axum::{extract::{ws::{Message, WebSocket}, Path, State, WebSocketUpgrade}, response::Response};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};
use crate::{auth, db, state::{NoteUpdate, SharedState}};

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientMessage {
    Authenticate { password: Option<String>, access_token: Option<String>, nickname: Option<String>, session_token: Option<String> },
    Update { content: String, owner_map: Option<String> },
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ServerMessage {
    Authenticated { workspace_title: String, note_title: String, content: String, owner_map: String },
    Document { content: String, revision_id: i64, updated_at: String, author: Option<String>, owner_map: String },
    Error { message: String },
}

pub async fn upgrade(ws: WebSocketUpgrade, Path((workspace_slug, note_slug)): Path<(String, String)>, State(state): State<SharedState>) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state, workspace_slug, note_slug))
}

async fn handle_socket(mut socket: WebSocket, state: SharedState, workspace_slug: String, note_slug: String) {
    info!(%workspace_slug, %note_slug, "note websocket connected");
    let Some(workspace) = db::find_workspace(&state.db, &workspace_slug).await.ok().flatten() else { warn!(%workspace_slug, %note_slug, "note websocket rejected: workspace not found"); let _=send_error(&mut socket,"Workspace not found").await; return; };
    let Some(note) = db::find_note(&state.db, workspace.id, &note_slug).await.ok().flatten() else { warn!(%workspace_slug, %note_slug, "note websocket rejected: note not found"); let _=send_error(&mut socket,"Note not found").await; return; };
    let (password, access_token, nickname, session_token) = match socket.recv().await {
        Some(Ok(Message::Text(text))) => match serde_json::from_str::<ClientMessage>(&text) {
            Ok(ClientMessage::Authenticate { password, access_token, nickname, session_token }) => (password, access_token, clean_nickname(nickname), session_token),
            _ => { let _=send_error(&mut socket,"Wymagane uwierzytelnienie").await; return; }
        }, _ => return
    };
    let nickname = match auth::authorize_nickname(&state, nickname, session_token).await { Ok(value) => value, Err(message) => { let _=send_error(&mut socket,&message).await; return; } };
    if workspace.password_hash.is_some() && !db::verify_workspace_password(&workspace, password.as_deref()) && !crate::api::verify_resource_access_token(&state, "workspace", &workspace_slug, access_token.as_deref()).await.unwrap_or(false) { warn!(workspace_id = workspace.id, note_id = note.id, "note websocket rejected: invalid workspace password"); let _=send_error(&mut socket,"Invalid password").await; return; }
    info!(workspace_id = workspace.id, note_id = note.id, nickname = ?nickname, "note websocket authenticated");
    if send(&mut socket,&ServerMessage::Authenticated { workspace_title:workspace.title.clone(), note_title:note.title.clone(), content:note.content.clone(), owner_map:note.owner_map.clone() }).await.is_err(){return;}
    let channel=state.note_channel(&workspace_slug,&note_slug).await;
    let mut updates=channel.subscribe();
    let (mut sender,mut receiver)=socket.split();
    loop { tokio::select! {
        incoming=receiver.next()=>match incoming {
            Some(Ok(Message::Text(text)))=>match serde_json::from_str::<ClientMessage>(&text) {
                Ok(ClientMessage::Update{content,owner_map})=>{
                    if content.len()>2_000_000 { let _=send_split(&mut sender,&ServerMessage::Error{message:"The document is too large".into()}).await; continue; }
                    let owner_map=owner_map.unwrap_or_else(||"[]".into());
                    match db::save_revision(&state.db,note.id,workspace.id,&content,nickname.as_deref(),&owner_map).await {
                        Ok((revision_id,updated_at))=>{let _=channel.send(NoteUpdate{content,revision_id,updated_at,author:nickname.clone(),owner_map});}
                        Err(error)=>warn!(%error, workspace_id = workspace.id, note_id = note.id, "failed to save revision"),
                    }
                }
                Ok(ClientMessage::Authenticate{..})=>{}, Err(error)=>warn!(%error,"invalid websocket message"),
            },
            Some(Ok(Message::Close(_)))|None=>break, Some(Ok(_))=>{}, Some(Err(error))=>{debug!(%error,"websocket receive error");break;}
        },
        update=updates.recv()=>match update {
            Ok(update)=>if send_split(&mut sender,&ServerMessage::Document{content:update.content,revision_id:update.revision_id,updated_at:update.updated_at,author:update.author,owner_map:update.owner_map}).await.is_err(){break;},
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_))=>if let Ok(Some(current))=db::find_note(&state.db,workspace.id,&note_slug).await { if send_split(&mut sender,&ServerMessage::Document{content:current.content,revision_id:0,updated_at:current.updated_at,author:None,owner_map:current.owner_map}).await.is_err(){break;} },
            Err(tokio::sync::broadcast::error::RecvError::Closed)=>break,
        }
    }}
    info!(workspace_id = workspace.id, note_id = note.id, "note websocket disconnected");
}
fn clean_nickname(value: Option<String>)->Option<String> {
    value.map(|v|v.trim().chars().take(40).collect::<String>()).filter(|v|!v.is_empty())
}
async fn send_error(socket:&mut WebSocket,message:&str)->Result<(),axum::Error> {
    send(socket,&ServerMessage::Error {
        message:message.into()
    }
    ).await
}
async fn send(socket:&mut WebSocket,message:&ServerMessage)->Result<(),axum::Error> {
    socket.send(Message::Text(serde_json::to_string(message).unwrap().into())).await
}
async fn send_split(sender:&mut futures_util::stream::SplitSink<WebSocket,Message>,message:&ServerMessage)->Result<(),axum::Error> {
    sender.send(Message::Text(serde_json::to_string(message).unwrap().into())).await
}

#[derive(Debug, Serialize)]
#[serde(tag="type",rename_all="snake_case")]
enum PadServerMessage {
    Authenticated { title: String, content: String, owner_map: String },
    Document { content: String, revision_id: i64, updated_at: String, author: Option<String>, owner_map: String },
    Error { message: String },
}
pub async fn upgrade_pad(ws:WebSocketUpgrade,Path(slug):Path<String>,State(state):State<SharedState>)->Response{
    ws.on_upgrade(move|socket|handle_pad_socket(socket,state,slug))
}
async fn handle_pad_socket(mut socket:WebSocket,state:SharedState,slug:String){
    info!(%slug, "pad websocket connected");
    let Some(pad)=db::find_pad(&state.db,&slug).await.ok().flatten() else {warn!(%slug, "pad websocket rejected: pad not found");let _=send_pad(&mut socket,&PadServerMessage::Error{message:"Note not found".into()}).await;return;};
    let (password,access_token,nickname,session_token)=match socket.recv().await{
        Some(Ok(Message::Text(text)))=>match serde_json::from_str::<ClientMessage>(&text){
            Ok(ClientMessage::Authenticate{password,access_token,nickname,session_token})=>(password,access_token,clean_nickname(nickname),session_token),
            _=>{let _=send_pad(&mut socket,&PadServerMessage::Error{message:"Wymagane uwierzytelnienie".into()}).await;return;}
        },_=>return
    };
    let nickname=match auth::authorize_nickname(&state,nickname,session_token).await{Ok(value)=>value,Err(message)=>{let _=send_pad(&mut socket,&PadServerMessage::Error{message}).await;return;}};
    if pad.password_hash.is_some() && !db::verify_pad_password(&pad,password.as_deref()) && !crate::api::verify_resource_access_token(&state,"pad",&slug,access_token.as_deref()).await.unwrap_or(false){warn!(pad_id = pad.id, "pad websocket rejected: invalid password");let _=send_pad(&mut socket,&PadServerMessage::Error{message:"Invalid password".into()}).await;return;}
    info!(pad_id = pad.id, nickname = ?nickname, "pad websocket authenticated");
    if send_pad(&mut socket,&PadServerMessage::Authenticated{title:pad.title.clone(),content:pad.content.clone(),owner_map:pad.owner_map.clone()}).await.is_err(){return;}
    let channel=state.pad_channel(&slug).await;
    let mut updates=channel.subscribe();
    let(mut sender,mut receiver)=socket.split();
    loop{tokio::select!{
        incoming=receiver.next()=>match incoming{
            Some(Ok(Message::Text(text)))=>match serde_json::from_str::<ClientMessage>(&text){
                Ok(ClientMessage::Update{content,owner_map})=>{
                    if content.len()>2_000_000 { let _=send_pad_split(&mut sender,&PadServerMessage::Error{message:"The document is too large".into()}).await; continue; }
                    let owner_map=owner_map.unwrap_or_else(||"[]".into());
                    if let Ok((revision_id,updated_at))=db::save_pad_revision(&state.db,pad.id,&content,nickname.as_deref(),&owner_map).await{
                        let _=channel.send(NoteUpdate{content,revision_id,updated_at,author:nickname.clone(),owner_map});
                    }
                }
                Ok(ClientMessage::Authenticate{..})=>{},
                Err(error)=>warn!(%error,"invalid pad websocket message"),
            },
            Some(Ok(Message::Close(_)))|None=>break,
            Some(Ok(_))=>{},
            Some(Err(error))=>{debug!(%error,"pad websocket receive error");break;}
        },
        update=updates.recv()=>match update{
            Ok(u)=>if send_pad_split(&mut sender,&PadServerMessage::Document{content:u.content,revision_id:u.revision_id,updated_at:u.updated_at,author:u.author,owner_map:u.owner_map}).await.is_err(){break;},
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_))=>if let Ok(Some(current))=db::find_pad(&state.db,&slug).await { if send_pad_split(&mut sender,&PadServerMessage::Document{content:current.content,revision_id:0,updated_at:current.updated_at,author:None,owner_map:current.owner_map}).await.is_err(){break;} },
            Err(tokio::sync::broadcast::error::RecvError::Closed)=>break,
        }
    }}
    info!(pad_id = pad.id, "pad websocket disconnected");
}
async fn send_pad(socket:&mut WebSocket,message:&PadServerMessage)->Result<(),axum::Error> {
    socket.send(Message::Text(serde_json::to_string(message).unwrap().into())).await
}
async fn send_pad_split(sender:&mut futures_util::stream::SplitSink<WebSocket,Message>,message:&PadServerMessage)->Result<(),axum::Error> {
    sender.send(Message::Text(serde_json::to_string(message).unwrap().into())).await
}
