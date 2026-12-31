use axum::{
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::IntoResponse,
};
use tokio::sync::broadcast::error::RecvError;

use crate::{
    app::AppState,
    events::{MessageLevel, ServerEvent},
};

async fn send_event(socket: &mut WebSocket, event: &ServerEvent) -> bool {
    if let Ok(msg_str) = serde_json::to_string(event) {
        socket.send(Message::Text(msg_str.into())).await.is_ok()
    } else {
        true
    }
}

async fn send_snapshot(socket: &mut WebSocket, state: &AppState) -> bool {
    for item in state.download_service.snapshot() {
        let update = ServerEvent::TrackUpdate {
            item: Box::new(item),
        };
        if !send_event(socket, &update).await {
            return false;
        }
    }
    for operation in state.events.snapshot_operations() {
        let update = ServerEvent::OperationProgress { operation };
        if !send_event(socket, &update).await {
            return false;
        }
    }
    true
}

async fn handle_download_events(mut socket: WebSocket, state: AppState) {
    let mut rx = state.events.subscribe();

    let welcome = ServerEvent::Message {
        message: "Connected to event stream".to_string(),
        level: MessageLevel::Info,
    };
    if !send_event(&mut socket, &welcome).await {
        return;
    }
    if !send_snapshot(&mut socket, &state).await {
        return;
    }

    loop {
        match rx.recv().await {
            Ok(event) => {
                if !send_event(&mut socket, &event).await {
                    break;
                }
            }
            Err(RecvError::Lagged(_)) => {
                if !send_snapshot(&mut socket, &state).await {
                    return;
                }
            }
            Err(RecvError::Closed) => break,
        }
    }
}

#[utoipa::path(
    method(get),
    path = "/api/download/events",
    responses(
        (status = 101, description = "WebSocket upgrade to stream download events")
    )
)]
pub async fn download_events(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_download_events(socket, state))
}
