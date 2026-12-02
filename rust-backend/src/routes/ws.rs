// routes/ws.rs — Real-time WebSocket handler
//
// Implements the real-time backend required by Session 12 of the INCO course:
// "Building a Real-Time Backend" using Actix-ws within Actix-web 4.
//
// Each connecting client gets its own lightweight async task.
// The WebSocket sends order status update notifications in JSON.
//
// Connection lifecycle:
//   1. HTTP GET /ws with "Upgrade: websocket" header
//   2. actix_ws::handle() upgrades the connection
//   3. Spawn async task to process the client's messages
//   4. Client receives JSON events as order statuses change
//   5. Client sends "close" or disconnects — task exits cleanly

use actix_web::{web, HttpRequest, HttpResponse};
use actix_ws::AggregatedMessage;
use futures_util::StreamExt;

/// WebSocket upgrade handler.
/// Registered as GET /ws in routes/mod.rs.
/// actix_ws::handle() performs the HTTP → WS upgrade handshake and
/// returns a session (for sending) and a stream (for receiving).
pub async fn ws_handler(
    req:    HttpRequest,
    stream: web::Payload,
) -> Result<HttpResponse, actix_web::Error> {
    let (response, mut session, stream) = actix_ws::handle(&req, stream)?;

    // Spawn a detached async task for this client's connection.
    // The main thread returns the upgrade response immediately —
    // the spawned task handles all further communication.
    actix_web::rt::spawn(async move {
        // Aggregate WebSocket continuation frames so each message arrives complete.
        let mut stream = stream
            .aggregate_continuations()
            .max_continuation_size(2_usize.pow(20)); // 1 MB max per message

        // Confirm the connection with a JSON welcome event.
        let _ = session.text(serde_json::json!({
            "type":    "connected",
            "message": "Modern Kikubo — real-time order updates active"
        }).to_string()).await;

        // Message loop — runs until the client disconnects or sends Close.
        while let Some(msg) = stream.next().await {
            match msg {
                Ok(AggregatedMessage::Text(text)) => {
                    // The client can subscribe to a specific order id:
                    // { "type": "subscribe", "orderId": "abc123" }
                    // For now we echo the message back as an acknowledgement.
                    let echo = serde_json::json!({
                        "type": "ack",
                        "data": text.as_ref(),
                    });
                    let _ = session.text(echo.to_string()).await;
                }

                Ok(AggregatedMessage::Ping(bytes)) => {
                    // Respond to ping to keep the connection alive through
                    // proxies that close idle WebSocket connections.
                    let _ = session.pong(&bytes).await;
                }

                Ok(AggregatedMessage::Close(reason)) => {
                    // Client requested a clean close — honour it.
                    let _ = session.close(reason).await;
                    break;
                }

                // Binary messages and stream errors terminate the connection.
                Err(_) | Ok(AggregatedMessage::Binary(_)) => break,

                // Continuation frames are handled by aggregate_continuations above.
                _ => {}
            }
        }
    });

    Ok(response)
}
