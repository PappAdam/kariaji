use core::convert::TryInto;
use core::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::anyhow;
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::modem::Modem;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::wifi::{
    self, AccessPointConfiguration, AuthMethod, BlockingWifi, ClientConfiguration, EspWifi,
};
use log::{info, warn};

const SSID: &str = env!("WIFI_SSID");
const PASSWORD: &str = env!("WIFI_PASS");
const _: () = assert!(
    PASSWORD.is_empty() || (PASSWORD.len() >= 8 && PASSWORD.len() <= 64),
    "WIFI_PASS must be empty (open AP) or 8-64 bytes for WPA2Personal"
);

// Wi-Fi channel, between 1 and 11
const CHANNEL: u8 = 11;

#[derive(Debug)]
pub enum WifiConnectError {
    InvalidInput(&'static str),
    ConnectionFailed(anyhow::Error),
}

impl fmt::Display for WifiConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => f.write_str(msg),
            Self::ConnectionFailed(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for WifiConnectError {}

#[derive(Clone)]
pub struct WifiService {
    wifi: Arc<Mutex<BlockingWifi<EspWifi<'static>>>>,
    connected: Arc<AtomicBool>,
    started: Arc<AtomicBool>,
    sta_ip: Arc<Mutex<Option<String>>>,
}

impl fmt::Debug for WifiService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WifiService")
            .field("connected", &self.connected.load(Ordering::Relaxed))
            .field("started", &self.started.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl WifiService {
    /// Creates a dormant Wi-Fi service without starting the radio until `activate()` is called.
    pub fn new(
        modem: Modem<'static>,
        sys_loop: EspSystemEventLoop,
        nvs: EspDefaultNvsPartition,
    ) -> anyhow::Result<Self> {
        let wifi =
            BlockingWifi::wrap(EspWifi::new(modem, sys_loop.clone(), Some(nvs))?, sys_loop)?;

        info!("WifiService initialized (dormant until activated)");

        Ok(Self {
            wifi: Arc::new(Mutex::new(wifi)),
            connected: Arc::new(AtomicBool::new(false)),
            started: Arc::new(AtomicBool::new(false)),
            sta_ip: Arc::new(Mutex::new(None)),
        })
    }

    /// Starts Wi-Fi in AP or Mixed (saved STA + AP) mode if it is not already started.
    pub fn activate(&self) -> anyhow::Result<()> {
        let mut wifi = self
            .wifi
            .lock()
            .map_err(|_| anyhow!("Wi-Fi lock poisoned"))?;

        if wifi.is_started().unwrap_or(false) {
            self.started.store(true, Ordering::Relaxed);
            return Ok(());
        }

        connect_wifi(&mut wifi)?;

        let is_connected = is_sta_connected(&wifi);
        let is_started = wifi.is_started().unwrap_or(false);
        let sta_ip = if is_connected {
            read_sta_ip(&wifi)
        } else {
            None
        };

        self.started.store(is_started, Ordering::Relaxed);
        self.connected.store(is_connected, Ordering::Relaxed);
        if let Ok(mut ip_guard) = self.sta_ip.lock() {
            *ip_guard = sta_ip;
        }

        Ok(())
    }

    pub fn is_connected(&self) -> bool {
        if let Ok(guard) = self.wifi.try_lock() {
            let connected = is_sta_connected(&guard);
            self.connected.store(connected, Ordering::Relaxed);
            return connected;
        }
        self.connected.load(Ordering::Relaxed)
    }

    pub fn is_started(&self) -> bool {
        if let Ok(guard) = self.wifi.try_lock() {
            let started = guard.is_started().unwrap_or(false);
            self.started.store(started, Ordering::Relaxed);
            return started;
        }
        self.started.load(Ordering::Relaxed)
    }

    pub fn sta_ip(&self) -> Option<String> {
        self.sta_ip.try_lock().ok().and_then(|guard| guard.clone())
    }

    pub fn connect_to_network(
        &self,
        client_ssid: &str,
        client_password: &str,
    ) -> Result<Option<String>, WifiConnectError> {
        if client_ssid.is_empty() {
            return Err(WifiConnectError::InvalidInput(
                "Client SSID cannot be empty",
            ));
        }
        if !client_password.is_empty() && !(8..=64).contains(&client_password.len()) {
            return Err(WifiConnectError::InvalidInput(
                "Client password must be empty or 8-64 bytes",
            ));
        }

        let client_auth_method = auth_method_for(client_password);
        let client_ssid = client_ssid.try_into().map_err(|_| {
            WifiConnectError::InvalidInput("Client SSID is too long (max 32 bytes)")
        })?;
        let client_password = client_password.try_into().map_err(|_| {
            WifiConnectError::InvalidInput("Client password is too long (max 64 bytes)")
        })?;

        let wifi_configuration = wifi::Configuration::Mixed(
            ClientConfiguration {
                ssid: client_ssid,
                password: client_password,
                auth_method: client_auth_method,
                ..Default::default()
            },
            default_ap_config(),
        );

        let mut wifi = self
            .wifi
            .lock()
            .map_err(|_| WifiConnectError::ConnectionFailed(anyhow!("Wi-Fi lock poisoned")))?;

        self.connected.store(false, Ordering::Relaxed);
        if let Ok(mut ip_guard) = self.sta_ip.lock() {
            *ip_guard = None;
        }

        let _ = wifi.disconnect();

        wifi.set_configuration(&wifi_configuration)
            .map_err(|err| WifiConnectError::ConnectionFailed(err.into()))?;

        if !wifi
            .is_started()
            .map_err(|err| WifiConnectError::ConnectionFailed(err.into()))?
        {
            wifi.start()
                .map_err(|err| WifiConnectError::ConnectionFailed(err.into()))?;
            self.started.store(true, Ordering::Relaxed);
            info!("Wifi started");
        }

        if let Err(err) = wifi.connect().and_then(|()| wifi.wait_netif_up()) {
            warn!("Client Wi-Fi connection failed ({err:?}); restoring AP-only mode");
            let ap_conf = wifi::Configuration::AccessPoint(default_ap_config());
            if let Err(restore_err) = wifi
                .set_configuration(&ap_conf)
                .and_then(|()| wifi.wait_netif_up())
            {
                warn!("Failed to restore AP-only mode: {restore_err:?}");
            }
            return Err(WifiConnectError::ConnectionFailed(err.into()));
        }

        let ip = read_sta_ip(&wifi);
        self.connected.store(true, Ordering::Relaxed);
        if let Ok(mut ip_guard) = self.sta_ip.lock() {
            *ip_guard = ip.clone();
        }

        info!("Wifi connected and netif up (ip = {ip:?})");
        Ok(ip)
    }
}

fn is_sta_connected(wifi: &BlockingWifi<EspWifi<'static>>) -> bool {
    let has_sta = matches!(
        wifi.get_configuration(),
        Ok(wifi::Configuration::Client(_) | wifi::Configuration::Mixed(_, _))
    );
    has_sta && wifi.is_connected().unwrap_or(false)
}

fn read_sta_ip(wifi: &BlockingWifi<EspWifi<'static>>) -> Option<String> {
    wifi.wifi()
        .sta_netif()
        .get_ip_info()
        .ok()
        .map(|info| info.ip.to_string())
}

fn auth_method_for(password: &str) -> AuthMethod {
    if password.is_empty() {
        AuthMethod::None
    } else {
        AuthMethod::WPA2Personal
    }
}

fn default_ap_config() -> AccessPointConfiguration {
    AccessPointConfiguration {
        ssid: SSID.try_into().unwrap(),
        ssid_hidden: true,
        auth_method: auth_method_for(PASSWORD),
        password: PASSWORD.try_into().unwrap(),
        channel: CHANNEL,
        ..Default::default()
    }
}

fn connect_wifi(wifi: &mut BlockingWifi<EspWifi<'static>>) -> anyhow::Result<()> {
    let wifi_configuration = match wifi.get_configuration() {
        Ok(wifi::Configuration::Client(sta)) if !sta.ssid.is_empty() => {
            wifi::Configuration::Mixed(sta, default_ap_config())
        }
        Ok(wifi::Configuration::Mixed(sta, _)) if !sta.ssid.is_empty() => {
            wifi::Configuration::Mixed(sta, default_ap_config())
        }
        _ => wifi::Configuration::AccessPoint(default_ap_config()),
    };

    wifi.set_configuration(&wifi_configuration)?;

    wifi.start()?;
    info!("Wifi started");

    let has_sta = matches!(wifi_configuration, wifi::Configuration::Mixed(_, _));

    if has_sta {
        if let Err(err) = wifi.connect().and_then(|()| wifi.wait_netif_up()) {
            warn!("Saved Wi-Fi connection failed ({err:?}); falling back to AP mode");
            let ap_conf = wifi::Configuration::AccessPoint(default_ap_config());
            wifi.set_configuration(&ap_conf)?;
            wifi.wait_netif_up()?;
        }
    } else {
        wifi.wait_netif_up()?;
    }

    info!("Wifi netif up");
    info!("Created Wi-Fi with WIFI_SSID `{SSID}` and WIFI_PASS `{PASSWORD}`");

    Ok(())
}
