use core::fmt;
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, ensure};
use embedded_svc::http::{Method, client::Client as HttpClient};
use esp_idf_svc::http::client::EspHttpConnection;
use log::info;
use serde::Deserialize;

const ADMINS_URL: &str = env!("ADMINS_URL");
const _: () = assert!(!ADMINS_URL.is_empty(), "ADMINS_URL must be set in .env");

const MAX_ADMINS_BODY_BYTES: usize = 65_536;
const READ_CHUNK_SIZE: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdminAvailability {
    Available {
        available_count: usize,
        total_count: usize,
    },
    NoneAvailable {
        total_count: usize,
    },
}

#[derive(Debug, Deserialize)]
struct AdminEntry {
    #[serde(default)]
    is_available: bool,
}

#[derive(Clone)]
pub struct HttpClientService {
    request_lock: Arc<Mutex<()>>,
}

impl fmt::Debug for HttpClientService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpClientService").finish_non_exhaustive()
    }
}

fn new_client() -> anyhow::Result<HttpClient<EspHttpConnection>> {
    let connection = EspHttpConnection::new(&esp_idf_svc::http::client::Configuration {
        crt_bundle_attach: Some(esp_idf_svc::sys::esp_crt_bundle_attach),
        ..Default::default()
    })?;
    Ok(HttpClient::wrap(connection))
}

impl HttpClientService {
    pub fn start() -> anyhow::Result<Self> {
        Ok(Self {
            request_lock: Arc::new(Mutex::new(())),
        })
    }

    #[allow(dead_code)]
    pub fn get_request(&self) -> anyhow::Result<()> {
        let availability = self.check_admins_availability()?;
        info!("Admin availability: {availability:?}");
        Ok(())
    }

    pub fn check_admins_availability(&self) -> anyhow::Result<AdminAvailability> {
        let _guard = self
            .request_lock
            .lock()
            .map_err(|_| anyhow!("HttpClientService lock poisoned"))?;

        let mut client = new_client()?;
        fetch_admins_availability(&mut client)
    }
}

fn fetch_admins_availability(
    client: &mut HttpClient<EspHttpConnection>,
) -> anyhow::Result<AdminAvailability> {
    let headers = [("accept", "application/json")];
    let request = client.request(Method::Get, ADMINS_URL, &headers)?;
    info!("-> GET {ADMINS_URL}");
    let mut response = request.submit()?;
    let status = response.status();
    info!("<- {status}");

    ensure!(
        (200..300).contains(&status),
        "Unexpected HTTP status {status} from {ADMINS_URL}"
    );

    let mut body = Vec::new();
    let mut chunk = [0u8; READ_CHUNK_SIZE];
    loop {
        let n = response.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        ensure!(
            body.len() + n <= MAX_ADMINS_BODY_BYTES,
            "Admins response exceeded {MAX_ADMINS_BODY_BYTES} bytes"
        );
        body.extend_from_slice(&chunk[..n]);
    }

    info!("Read {} bytes from admins endpoint", body.len());
    let admins: Vec<AdminEntry> = serde_json::from_slice(&body)
        .map_err(|err| anyhow!("Failed to parse admins JSON: {err}"))?;

    let total_count = admins.len();
    let available_count = admins.iter().filter(|a| a.is_available).count();

    if available_count == 0 {
        info!("Admins check: 0/{total_count} available");
        Ok(AdminAvailability::NoneAvailable { total_count })
    } else {
        info!("Admins check: {available_count}/{total_count} available");
        Ok(AdminAvailability::Available {
            available_count,
            total_count,
        })
    }
}
