use core::fmt;

use embedded_svc::http::{Method, client::Client as HttpClient};
use esp_idf_svc::http::client::EspHttpConnection;

pub struct HttpClientService {
    client: HttpClient<EspHttpConnection>,
}

impl fmt::Debug for HttpClientService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpClientService").finish_non_exhaustive()
    }
}

impl HttpClientService {
    pub fn start() -> anyhow::Result<Self> {
        let connection = EspHttpConnection::new(&esp_idf_svc::http::client::Configuration {
            crt_bundle_attach: Some(esp_idf_svc::sys::esp_crt_bundle_attach),
            ..Default::default()
        })?;
        let client = HttpClient::wrap(connection);
        Ok(Self { client })
    }

    pub fn get_request(&mut self) -> anyhow::Result<()> {
        let res = self.get_admins_page();
        if res.is_err() {
            if let Ok(fresh) = Self::start() {
                self.client = fresh.client;
            }
        }
        res
    }

    fn get_admins_page(&mut self) -> anyhow::Result<()> {
        let headers = [("accept", "application/json")];
        let url = "https://dobozka.duckdns.org/api/admins";
        let request = self.client.request(Method::Get, url, &headers)?;
        log::info!("-> GET {url}");
        let mut response = request.submit()?;
        let status = response.status();
        log::info!("<- {status}");
        let mut body = Vec::new();
        let mut chunk = [0u8; 1024];
        loop {
            let n = response.read(&mut chunk)?;
            if n == 0 {
                break;
            }
            if body.len() < 4096 {
                let take = n.min(4096 - body.len());
                body.extend_from_slice(&chunk[..take]);
            }
        }

        log::info!("Read {} bytes (kept {})", body.len(), body.len());
        match std::str::from_utf8(&body) {
            Ok(s) => log::info!("Response body: {s}"),
            Err(e) => log::error!("Error decoding response body: {e}"),
        }

        Ok(())
    }
}
