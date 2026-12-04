// routes/ws.rs — Real-time WebSocket handler with shared broadcast
//
// Every connected client subscribes to a tokio::sync::broadcast channel.
// When an order status changes (orders.rs / delivery.rs), the handler sends
// a JSON event on that channel and every active WS client receives it.

use actix_web::{web, HttpRequest, HttpResponse};
use actix_ws::AggregatedMessage;
use futures_util::StreamExt;
use tokio::sync::broadcast;

pub async fn ws_handler(
    req:       HttpRequest,
    stream:    web::Payload,
    broadcast: web::Data<broadcast::Sender<String>>,
) -> Result<HttpResponse, actix_web::Error> {
    let (response, mut session, stream) = actix_ws::handle(&req, stream)?;
    let mut rx = broadcast.subscribe();

    actix_web::rt::spawn(async move {
        let mut stream = stream
            .aggregate_continuations()
            .max_continuation_size(2_usize.pow(20));

        // Welcome frame so the frontend knows the socket is live.
        let _ = session.text(serde_json::json!({
            "type":    "connected",
            "message": "Modern Kikubo — real-time order updates active"
        }).to_string()).await;

        loop {
            tokio::select! {
                // Forward any broadcast message straight to this client.
                broadcast_msg = rx.recv() => {
                    match broadcast_msg {
                        Ok(text) => { let _ = session.text(text).await; }
                        Err(_)   => break,
                    }
                }

                // Handle incoming WS frames from this client.
                ws_msg = stream.next() => {
                    match ws_msg {
                        Some(Ok(AggregatedMessage::Ping(bytes))) => {
                            let _ = session.pong(&bytes).await;
                        }
                        Some(Ok(AggregatedMessage::Close(reason))) => {
                            let _ = session.close(reason).await;
                            break;
                        }
                        None
                        | Some(Err(_))
                        | Some(Ok(AggregatedMessage::Binary(_))) => break,
                        _ => {}
                    }
                }
            }
        }
    });

    Ok(response)
}
