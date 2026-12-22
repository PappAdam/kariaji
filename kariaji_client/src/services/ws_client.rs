use core::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use esp_idf_svc::ws::client::{
    EspWebSocketClient, EspWebSocketClientConfig, WebSocketEventType,
};
use log::{info, warn};

const WS_URL: &str = env!("WS_URL");
const BOX_OPEN_HASH: &str = env!("BOX_OPEN_HASH");
const _: () = assert!(!WS_URL.is_empty(), "WS_URL must be set in .env");
const _: () = assert!(
    !BOX_OPEN_HASH.is_empty(),
    "BOX_OPEN_HASH must be set in .env"
);

/// Connects outbound to the backend WebSocket endpoint and watches for the box-open hash.
pub struct WsClientService {
    client: Option<EspWebSocketClient<'static>>,
    connected: Arc<AtomicBool>,
    open_requested: Arc<AtomicBool>,
}

impl fmt::Debug for WsClientService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WsClientService")
            .field("started", &self.client.is_some())
            .field("connected", &self.connected.load(Ordering::Relaxed))
            .field(
                "open_requested",
                &self.open_requested.load(Ordering::Relaxed),
            )
            .finish_non_exhaustive()
    }
}

impl WsClientService {
    pub fn new() -> Self {
        Self {
            client: None,
            connected: Arc::new(AtomicBool::new(false)),
            open_requested: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn ensure_connected(&mut self) -> anyhow::Result<()> {
        if self.client.is_some() {
            return Ok(());
        }

        let connected = self.connected.clone();
        let open_requested = self.open_requested.clone();
        let mut text_buf = String::new();

        let config = EspWebSocketClientConfig {
            buffer_size: 1024,
            reconnect_timeout_ms: Duration::from_secs(5),
            network_timeout_ms: Duration::from_secs(10),
            ping_interval_sec: Duration::from_secs(15),
            pingpong_timeout_sec: Duration::from_secs(10),
            crt_bundle_attach: Some(esp_idf_svc::sys::esp_crt_bundle_attach),
            ..Default::default()
        };

        info!("Connecting WebSocket client to {WS_URL}");
        let client = EspWebSocketClient::new(WS_URL, &config, Duration::from_secs(5), move |event| {
            match event {
                Ok(ev) => match &ev.event_type {
                    WebSocketEventType::Connected => {
                        connected.store(true, Ordering::Relaxed);
                        text_buf.clear();
                        info!("WebSocket connected to {WS_URL}");
                    }
                    WebSocketEventType::Disconnected
                    | WebSocketEventType::Closed
                    | WebSocketEventType::Close(_) => {
                        connected.store(false, Ordering::Relaxed);
                        text_buf.clear();
                        warn!("WebSocket disconnected");
                    }
                    WebSocketEventType::Text(msg) => {
                        if let Some(Ok(full)) = msg.complete_str() {
                            handle_text_message(full, &open_requested);
                            return;
                        }

                        if msg.is_first() {
                            text_buf.clear();
                        }
                        if let Ok(chunk) = core::str::from_utf8(msg.data()) {
                            if text_buf.len() + chunk.len() <= 1024 {
                                text_buf.push_str(chunk);
                            }
                        }
                        if msg.is_last() {
                            handle_text_message(&text_buf, &open_requested);
                            text_buf.clear();
                        }
                    }
                    _ => {}
                },
                Err(err) => {
                    connected.store(false, Ordering::Relaxed);
                    warn!("WebSocket event error: {err:?}");
                }
            }
        })?;

        self.client = Some(client);
        Ok(())
    }

    /// Returns `true` once when a valid open hash has been received since the previous check.
    pub fn take_open_requested(&self) -> bool {
        self.open_requested.swap(false, Ordering::AcqRel)
    }

    #[allow(dead_code)]
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }
}

fn handle_text_message(payload: &str, open_requested: &AtomicBool) {
    if payload.trim() == BOX_OPEN_HASH {
        info!("Received valid BOX_OPEN_HASH over WebSocket");
        open_requested.store(true, Ordering::Release);
    } else {
        warn!("Ignoring unexpected WebSocket message ({} bytes)", payload.len());
    }
}

