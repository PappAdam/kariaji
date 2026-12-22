use std::sync::atomic::Ordering;

use axum::{
    Router,
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::Response,
    routing::get,
};
use tokio::sync::broadcast::error::RecvError;

use crate::AppState;

pub fn ws_route() -> Router<AppState> {
    Router::new().route("/", get(ws_handler))
}

pub async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: AppState) {
    let mut open_rx = state.open_tx.subscribe();
    tracing::info!("ESP WebSocket client connected");

    if state.state.load(Ordering::Relaxed) && !state.box_open_hash.is_empty() {
        if let Err(err) = socket
            .send(Message::Text(state.box_open_hash.clone().into()))
            .await
        {
            tracing::warn!("Failed to send initial open hash over WebSocket: {err}");
            return;
        }
    }

    loop {
        tokio::select! {
            recv = open_rx.recv() => {
                match recv {
                    Ok(()) | Err(RecvError::Lagged(_)) => {
                        if state.box_open_hash.is_empty() {
                            tracing::error!("BOX_OPEN_HASH is empty; cannot send open command");
                            continue;
                        }
                        if let Err(err) = socket
                            .send(Message::Text(state.box_open_hash.clone().into()))
                            .await
                        {
                            tracing::warn!("Failed to send open hash over WebSocket: {err}");
                            break;
                        }
                        tracing::info!("Sent box open hash over WebSocket");
                    }
                    Err(RecvError::Closed) => break,
                }
            }
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Ping(payload))) => {
                        if socket.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    Some(Ok(_)) => {}
                }
            }
        }
    }

    tracing::info!("ESP WebSocket client disconnected");
}

