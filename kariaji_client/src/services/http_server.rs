use core::fmt;

use esp_idf_svc::http::Method;
use esp_idf_svc::http::server::EspHttpServer;
use esp_idf_svc::io::{Read, Write};
use log::{info, warn};
use serde::{Deserialize, Serialize};

use crate::services::http_client::{AdminAvailability, HttpClientService};
use crate::services::wifi::{WifiConnectError, WifiService};

static INDEX_HTML: &str = include_str!("../http_server_page.html");

// Max payload length (fits 32-byte SSID + 64-byte password JSON with escaping)
const MAX_LEN: usize = 512;

// Larger stack for mbedTLS + serde_json inside HTTP handlers
const STACK_SIZE: usize = 16384;

#[derive(Deserialize)]
struct FormData {
    ssid: String,
    #[serde(default)]
    password: String,
}

#[derive(Serialize)]
struct StatusResponse {
    connected: bool,
    ip: Option<String>,
    admin_status: &'static str,
    message: String,
}

pub struct HttpServerService {
    server: Option<EspHttpServer<'static>>,
    wifi: WifiService,
    http_client: HttpClientService,
}

impl fmt::Debug for HttpServerService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpServerService")
            .field("started", &self.server.is_some())
            .finish_non_exhaustive()
    }
}

impl HttpServerService {
    /// Creates a dormant HTTP server service that starts only when `ensure_started()` is called.
    pub fn new(wifi: WifiService, http_client: HttpClientService) -> Self {
        Self {
            server: None,
            wifi,
            http_client,
        }
    }

    pub fn is_started(&self) -> bool {
        self.server.is_some()
    }

    pub fn ensure_started(&mut self) -> anyhow::Result<()> {
        if self.server.is_some() {
            return Ok(());
        }

        let mut server = create_server()?;

        server.fn_handler("/", Method::Get, |req| {
            let headers = [("Content-Type", "text/html; charset=utf-8")];
            req.into_response(200, Some("OK"), &headers)?
                .write_all(INDEX_HTML.as_bytes())
                .map(|_| ())
        })?;

        let status_wifi = self.wifi.clone();
        let status_http_client = self.http_client.clone();
        server.fn_handler::<anyhow::Error, _>("/status", Method::Get, move |req| {
            let payload = if !status_wifi.is_connected() {
                StatusResponse {
                    connected: false,
                    ip: None,
                    admin_status: "not_connected",
                    message: String::new(),
                }
            } else {
                let ip = status_wifi.sta_ip();
                let (admin_status, message) = match status_http_client.check_admins_availability() {
                    Ok(AdminAvailability::NoneAvailable { total_count }) => {
                        info!("GET /status: no available admins (0/{total_count})");
                        (
                            "none_available",
                            "Csatlakozva a Wi-Fihez, de hiba: nincs elérhető admin!".to_owned(),
                        )
                    }
                    Ok(AdminAvailability::Available {
                        available_count,
                        total_count,
                    }) => {
                        info!("GET /status: {available_count}/{total_count} admins available");
                        (
                            "available",
                            format!("Csatlakozva a Wi-Fihez. Elérhető adminok: {available_count}."),
                        )
                    }
                    Err(err) => {
                        warn!("GET /status: failed to query admins: {err:?}");
                        (
                            "error",
                            "Csatlakozva a Wi-Fihez, de az adminok lekérdezése sikertelen."
                                .to_owned(),
                        )
                    }
                };
                StatusResponse {
                    connected: true,
                    ip,
                    admin_status,
                    message,
                }
            };

            write_json_ok(req, &payload)
        })?;

        let post_wifi = self.wifi.clone();
        let post_http_client = self.http_client.clone();
        server.fn_handler::<anyhow::Error, _>("/post", Method::Post, move |mut req| {
            let len = req
                .header("Content-Length")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);

            if len > MAX_LEN as u64 {
                req.into_status_response(413)?
                    .write_all("Request too big".as_bytes())?;
                return Ok(());
            }

            let mut buf = vec![0; len as usize];
            req.read_exact(&mut buf)?;

            let form = match serde_json::from_slice::<FormData>(&buf) {
                Ok(form) => form,
                Err(_) => {
                    req.into_status_response(400)?
                        .write_all("Invalid JSON payload".as_bytes())?;
                    return Ok(());
                }
            };

            match post_wifi.connect_to_network(&form.ssid, &form.password) {
                Ok(ip) => {
                    let ip_suffix = match &ip {
                        Some(ip) => format!(" (IP: {ip})"),
                        None => String::new(),
                    };
                    let (admin_status, message) = match post_http_client.check_admins_availability()
                    {
                        Ok(AdminAvailability::NoneAvailable { total_count }) => {
                            info!("POST /post: no available admins (0/{total_count})");
                            (
                                "none_available",
                                format!(
                                    "Csatlakozva a '{}' hálózathoz{ip_suffix}.\nHiba: nincs elérhető admin!",
                                    form.ssid
                                ),
                            )
                        }
                        Ok(AdminAvailability::Available {
                            available_count,
                            total_count,
                        }) => {
                            info!("POST /post: {available_count}/{total_count} admins available");
                            (
                                "available",
                                format!(
                                    "Csatlakozva a '{}' hálózathoz{ip_suffix}. Elérhető adminok: {available_count}.",
                                    form.ssid
                                ),
                            )
                        }
                        Err(err) => {
                            warn!("POST /post: failed to query admins: {err:?}");
                            (
                                "error",
                                format!(
                                    "Csatlakozva a '{}' hálózathoz{ip_suffix}, de az adminok lekérdezése sikertelen.",
                                    form.ssid
                                ),
                            )
                        }
                    };

                    let payload = StatusResponse {
                        connected: true,
                        ip,
                        admin_status,
                        message,
                    };
                    write_json_ok(req, &payload)?;
                }
                Err(WifiConnectError::InvalidInput(msg)) => {
                    let mut resp = req.into_status_response(400)?;
                    resp.write_all(msg.as_bytes())?;
                }
                Err(WifiConnectError::ConnectionFailed(err)) => {
                    warn!("Failed to connect to Wi-Fi '{}': {err:?}", form.ssid);
                    let mut resp = req.into_status_response(502)?;
                    write!(resp, "Failed to connect to '{}': {err}", form.ssid)?;
                }
            }

            Ok(())
        })?;

        info!("HTTP server started");
        self.server = Some(server);

        Ok(())
    }

    #[allow(dead_code)]
    pub fn server(&self) -> Option<&EspHttpServer<'static>> {
        self.server.as_ref()
    }

    #[allow(dead_code)]
    pub fn server_mut(&mut self) -> Option<&mut EspHttpServer<'static>> {
        self.server.as_mut()
    }
}

fn write_json_ok<T: Serialize>(
    req: esp_idf_svc::http::server::Request<&mut esp_idf_svc::http::server::EspHttpConnection<'_>>,
    payload: &T,
) -> anyhow::Result<()> {
    let body = serde_json::to_vec(payload)?;
    let headers = [("Content-Type", "application/json; charset=utf-8")];
    req.into_response(200, Some("OK"), &headers)?
        .write_all(&body)?;
    Ok(())
}

fn create_server() -> anyhow::Result<EspHttpServer<'static>> {
    let server_configuration = esp_idf_svc::http::server::Configuration {
        stack_size: STACK_SIZE,
        ..Default::default()
    };

    Ok(EspHttpServer::new(&server_configuration)?)
}
