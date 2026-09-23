use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::Mutex;

use super::{WebhookDeliverer, WebhookTarget};
use crate::bus::EventBus;
use crate::types::{EventType, GatewayEvent};

/// Start a tiny HTTP server that collects POST bodies.
/// Returns the bound address and a shared collector.
async fn start_collector() -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let received: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let received_clone = received.clone();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            let received_clone = received_clone.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(stream);
                // Read request line + headers until blank line.
                let mut headers = String::new();
                loop {
                    let mut line = String::new();
                    let n = reader.read_line(&mut line).await.unwrap_or(0);
                    if n == 0 || line == "\r\n" || line == "\n" {
                        break;
                    }
                    headers.push_str(&line);
                }
                // Extract Content-Length.
                let content_length: usize = headers
                    .lines()
                    .find(|l| l.to_lowercase().starts_with("content-length:"))
                    .and_then(|l| l.split(':').nth(1))
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(0);
                // Read body.
                let mut body = vec![0u8; content_length];
                if content_length > 0 {
                    use tokio::io::AsyncReadExt;
                    let _ = reader.read_exact(&mut body).await;
                }
                if !body.is_empty() {
                    received_clone
                        .lock()
                        .await
                        .push(String::from_utf8_lossy(&body).to_string());
                }
                // Send 200 OK.
                let mut stream = reader.into_inner();
                let _ = stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
            });
        }
    });

    (addr, received)
}

#[tokio::test]
async fn webhook_delivers_matching_event() {
    let (addr, received) = start_collector().await;

    let bus = EventBus::new(16);
    let deliverer = WebhookDeliverer::new();

    deliverer.start_delivery(
        &bus,
        WebhookTarget {
            name: "test-wh".into(),
            url: format!("http://{addr}/webhook"),
            events: HashSet::from([EventType::CacheHit]),
            auth_token: None,
            max_retries: 1,
        },
    );

    // Publish a matching event.
    bus.publish(GatewayEvent::CacheHit {
        request_id: "r1".into(),
        key: "k".into(),
    });

    // Give the delivery task time to run.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    let bodies = received.lock().await;
    assert_eq!(bodies.len(), 1, "should have received exactly one delivery");
    assert!(
        bodies[0].contains("CacheHit"),
        "body should contain event type"
    );
}

#[tokio::test]
async fn webhook_skips_non_matching_event() {
    let (addr, received) = start_collector().await;

    let bus = EventBus::new(16);
    let deliverer = WebhookDeliverer::new();

    deliverer.start_delivery(
        &bus,
        WebhookTarget {
            name: "test-wh-filtered".into(),
            url: format!("http://{addr}/webhook"),
            events: HashSet::from([EventType::CacheHit]),
            auth_token: None,
            max_retries: 1,
        },
    );

    // Publish a non-matching event.
    bus.publish(GatewayEvent::CacheMiss {
        request_id: "r1".into(),
        key: "k".into(),
    });

    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    let bodies = received.lock().await;
    assert_eq!(bodies.len(), 0, "should not receive non-matching events");
}
