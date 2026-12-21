use core::fmt;

use esp_idf_svc::http::Method;
use esp_idf_svc::http::server::EspHttpServer;
use esp_idf_svc::io::{Read, Write};
use log::{info, warn};
use serde::Deserialize;

use crate::services::wifi::{WifiConnectError, WifiService};

static INDEX_HTML: &str = include_str!("../http_server_page.html");

// Max payload length (fits 32-byte SSID + 64-byte password JSON with escaping)
const MAX_LEN: usize = 512;

// Need lots of stack to parse JSON
const STACK_SIZE: usize = 10240;

#[derive(Deserialize)]
struct FormData {
    ssid: String,
    #[serde(default)]
    password: String,
}

pub struct HttpServerService {
    server: EspHttpServer<'static>,
}

impl fmt::Debug for HttpServerService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpServerService").finish_non_exhaustive()
    }
}

impl HttpServerService {
    pub fn start(wifi: WifiService) -> anyhow::Result<Self> {
        let mut server = create_server()?;

        server.fn_handler("/", Method::Get, |req| {
            req.into_ok_response()?
                .write_all(INDEX_HTML.as_bytes())
                .map(|_| ())
        })?;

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

            match wifi.connect_to_network(&form.ssid, &form.password) {
                Ok(Some(ip)) => {
                    let mut resp = req.into_ok_response()?;
                    write!(resp, "Connected to '{}' (IP: {ip}).", form.ssid)?;
                }
                Ok(None) => {
                    let mut resp = req.into_ok_response()?;
                    write!(resp, "Connected to '{}'.", form.ssid)?;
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

        Ok(Self { server })
    }

    #[allow(dead_code)]
    pub fn server(&self) -> &EspHttpServer<'static> {
        &self.server
    }

    #[allow(dead_code)]
    pub fn server_mut(&mut self) -> &mut EspHttpServer<'static> {
        &mut self.server
    }
}

fn create_server() -> anyhow::Result<EspHttpServer<'static>> {
    let server_configuration = esp_idf_svc::http::server::Configuration {
        stack_size: STACK_SIZE,
        ..Default::default()
    };

    Ok(EspHttpServer::new(&server_configuration)?)
}
