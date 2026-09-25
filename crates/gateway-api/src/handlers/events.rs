use std::convert::Infallible;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Extension, Path, Query};
use axum::http::StatusCode;
use axum::response::Response;
use axum::response::sse::{Event as SseEvent, KeepAlive, Sse};
use futures::Stream;
use serde::Deserialize;
use tokio::sync::broadcast;

use crate::AppState;
use gateway_events::subscription::CreateSubscriptionRequest;
use gateway_events::types::EventType;

/// Query parameters for the SSE stream endpoint.
#[derive(Debug, Deserialize)]
pub(crate) struct SseQuery {
    /// Comma-separated list of event types to filter. Empty = all events.
    pub events: Option<String>,
}

/// Query parameters for the WebSocket stream endpoint.
#[derive(Debug, Deserialize)]
pub(crate) struct WsQuery {
    /// Comma-separated list of event types to filter. Empty = all events.
    pub events: Option<String>,
}

/// Parse a comma-separated event type filter string into a set of EventTypes.
fn parse_event_filter(raw: &Option<String>) -> Option<std::collections::HashSet<EventType>> {
    raw.as_ref().map(|s| {
        s.split(',')
            .filter_map(|part| serde_json::from_str::<EventType>(&format!("\"{}\"", part.trim())).ok())
            .collect()
    })
}

/// A Stream wrapper around a broadcast::Receiver that yields serialized SSE events.
struct EventStream {
    rx: broadcast::Receiver<gateway_events::types::GatewayEvent>,
    filter: Option<std::collections::HashSet<EventType>>,
}

impl Stream for EventStream {
    type Item = Result<SseEvent, Infallible>;

    fn poll_next(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        use std::task::Poll;
        use tokio::sync::broadcast::error::TryRecvError;

        match self.rx.try_recv() {
            Ok(event) => {
                // Apply filter if present.
                if let Some(ref types) = self.filter
                    && !types.contains(&event.event_type())
                {
                    cx.waker().wake_by_ref();
                    return Poll::Pending;
                }
                match serde_json::to_string(&event) {
                    Ok(data) => {
                        let event_name =
                            serde_json::to_string(&event.event_type()).unwrap_or_else(|_| "unknown".into());
                        // Remove surrounding quotes from JSON string.
                        let event_name = event_name.trim_matches('"').to_string();
                        let sse_event = SseEvent::default().event(event_name).data(data);
                        Poll::Ready(Some(Ok(sse_event)))
                    }
                    Err(e) => {
                        tracing::warn!("Failed to serialize event for SSE: {e}");
                        cx.waker().wake_by_ref();
                        Poll::Pending
                    }
                }
            }
            Err(TryRecvError::Lagged(n)) => {
                tracing::warn!("SSE subscriber lagged, skipped {n} events");
                cx.waker().wake_by_ref();
                Poll::Pending
            }
            Err(TryRecvError::Empty) => {
                // No events ready — schedule a re-poll.
                cx.waker().wake_by_ref();
                Poll::Pending
            }
            Err(TryRecvError::Closed) => Poll::Ready(None),
        }
    }
}

// ── REST Management Endpoints ────────────────────────────────────────────

/// GET /events — List available event types with descriptions.
pub(crate) async fn list_event_types() -> Json<serde_json::Value> {
    let types = serde_json::json!([
        { "name": "RequestReceived", "description": "A request was received by the gateway" },
        { "name": "RequestForwarded", "description": "A request was forwarded to a provider" },
        { "name": "ResponseReceived", "description": "A response was received from a provider" },
        { "name": "ResponseSent", "description": "A response was sent to the client" },
        { "name": "ErrorOccurred", "description": "An error occurred during request processing" },
        { "name": "ProviderAdded", "description": "A new provider was added to the gateway" },
        { "name": "ProviderRemoved", "description": "A provider was removed from the gateway" },
        { "name": "ProviderHealthChanged", "description": "A provider's health status changed" },
        { "name": "ConfigReloaded", "description": "Gateway configuration was reloaded" },
        { "name": "CacheHit", "description": "A cached response was served" },
        { "name": "CacheMiss", "description": "No cached response was available" },
        { "name": "RateLimitExceeded", "description": "A rate limit was exceeded" },
    ]);
    Json(types)
}

/// POST /events/subscribe — Create a webhook subscription.
pub(crate) async fn create_subscription(
    Extension(state): Extension<Arc<AppState>>,
    Json(req): Json<CreateSubscriptionRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    if req.name.is_empty() || req.url.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": { "message": "name and url are required" } })),
        ));
    }

    let sub = state.subscription_store.create(req).await;

    tracing::info!(subscription_id = %sub.id, name = %sub.name, "webhook subscription created");

    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(&sub).expect("subscription is serializable")),
    ))
}

/// GET /events/subscriptions — List all active webhook subscriptions.
pub(crate) async fn list_subscriptions(Extension(state): Extension<Arc<AppState>>) -> Json<serde_json::Value> {
    let subs = state.subscription_store.list().await;
    Json(serde_json::json!({
        "subscriptions": subs,
        "count": subs.len(),
    }))
}

/// DELETE /events/subscribe/:id — Remove a webhook subscription.
pub(crate) async fn delete_subscription(
    Extension(state): Extension<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    if state.subscription_store.delete(&id).await {
        tracing::info!(subscription_id = %id, "webhook subscription deleted");
        Ok(Json(serde_json::json!({ "deleted": true })))
    } else {
        Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": { "message": "subscription not found" } })),
        ))
    }
}

// ── SSE / WebSocket Streaming ────────────────────────────────────────────

/// GET /events/stream — Server-Sent Events endpoint.
///
/// Streams gateway events to the client as SSE. Supports optional event type
/// filtering via `?events=CacheHit,RateLimitExceeded`.
pub(crate) async fn sse_stream(
    Extension(state): Extension<Arc<AppState>>,
    Query(query): Query<SseQuery>,
) -> Sse<impl Stream<Item = Result<SseEvent, Infallible>>> {
    let filter = parse_event_filter(&query.events);
    let rx = state.event_bus.subscribe();

    let event_stream = EventStream { rx, filter };

    Sse::new(event_stream).keep_alive(KeepAlive::default())
}

/// GET /events/ws — WebSocket endpoint.
///
/// Streams gateway events to the client as JSON messages. Supports optional
/// event type filtering via `?events=CacheHit,RateLimitExceeded`.
pub(crate) async fn ws_stream(
    Extension(state): Extension<Arc<AppState>>,
    Query(query): Query<WsQuery>,
    ws: axum::extract::ws::WebSocketUpgrade,
) -> Response {
    let filter = parse_event_filter(&query.events);

    ws.on_upgrade(move |socket| handle_ws_socket(state, socket, filter))
}

/// Handle a single WebSocket connection, streaming events as JSON.
async fn handle_ws_socket(
    state: Arc<AppState>,
    mut socket: axum::extract::ws::WebSocket,
    filter: Option<std::collections::HashSet<EventType>>,
) {
    use axum::extract::ws::Message;
    let mut rx = state.event_bus.subscribe();

    // Send a welcome message.
    let welcome = serde_json::json!({
        "type": "connected",
        "message": "Event stream connected",
        "subscriber_count": state.event_bus.subscriber_count(),
    });
    if socket
        .send(Message::Text(welcome.to_string()))
        .await
        .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            // Forward events to the WebSocket client.
            event = rx.recv() => {
                match event {
                    Ok(evt) => {
                        if let Some(ref types) = filter
                            && !types.contains(&evt.event_type())
                        {
                            continue;
                        }
                        match serde_json::to_string(&evt) {
                            Ok(data) => {
                                if socket.send(Message::Text(data)).await.is_err() {
                                    break; // Client disconnected.
                                }
                            }
                            Err(e) => {
                                tracing::warn!("Failed to serialize event for WS: {e}");
                            }
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        tracing::warn!("WS subscriber lagged, skipped {n} events");
                    }
                    Err(broadcast::error::RecvError::Closed) => {
                        break;
                    }
                }
            }
            // Handle incoming messages (ping/pong/close).
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(Message::Ping(data))) => {
                        let _ = socket.send(Message::Pong(data)).await;
                    }
                    _ => {} // Ignore text/binary from client.
                }
            }
        }
    }

    tracing::debug!("WebSocket event stream closed");
}
