use core::convert::TryInto;
use core::fmt;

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

pub struct WifiService {
    wifi: BlockingWifi<EspWifi<'static>>,
}

impl fmt::Debug for WifiService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WifiService").finish_non_exhaustive()
    }
}

impl WifiService {
    pub fn start(
        modem: Modem<'static>,
        sys_loop: EspSystemEventLoop,
        nvs: EspDefaultNvsPartition,
    ) -> anyhow::Result<Self> {
        let mut wifi =
            BlockingWifi::wrap(EspWifi::new(modem, sys_loop.clone(), Some(nvs))?, sys_loop)?;

        connect_wifi(&mut wifi)?;

        Ok(Self { wifi })
    }

    #[allow(dead_code)]
    pub fn driver(&self) -> &BlockingWifi<EspWifi<'static>> {
        &self.wifi
    }

    #[allow(dead_code)]
    pub fn driver_mut(&mut self) -> &mut BlockingWifi<EspWifi<'static>> {
        &mut self.wifi
    }

    #[allow(dead_code)]
    pub fn connect_to_network(
        &mut self,
        client_ssid: &str,
        client_password: &str,
    ) -> anyhow::Result<()> {
        let client_auth_method = auth_method_for(client_password);
        let client_ssid = client_ssid
            .try_into()
            .map_err(|_| anyhow!("Client SSID is too long (max 32 bytes)"))?;
        let client_password = client_password
            .try_into()
            .map_err(|_| anyhow!("Client password is too long (max 64 bytes)"))?;

        let wifi_configuration = wifi::Configuration::Mixed(
            ClientConfiguration {
                ssid: client_ssid,
                password: client_password,
                auth_method: client_auth_method,
                ..Default::default()
            },
            default_ap_config(),
        );

        self.wifi.set_configuration(&wifi_configuration)?;

        if !self.wifi.is_started()? {
            self.wifi.start()?;
            info!("Wifi started");
        }

        if let Err(err) = self.wifi.connect().and_then(|()| self.wifi.wait_netif_up()) {
            warn!("Client Wi-Fi connection failed ({err:?}); restoring AP-only mode");
            let ap_conf = wifi::Configuration::AccessPoint(default_ap_config());
            self.wifi.set_configuration(&ap_conf)?;
            self.wifi.wait_netif_up()?;
            return Err(err.into());
        }

        info!("Wifi connected and netif up");
        Ok(())
    }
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
            wifi::Configuration::Client(sta)
        }
        Ok(wifi::Configuration::Mixed(sta, ap)) if !sta.ssid.is_empty() => {
            wifi::Configuration::Mixed(sta, ap)
        }
        Ok(wifi::Configuration::AccessPoint(ap)) if !ap.ssid.is_empty() => {
            wifi::Configuration::AccessPoint(ap)
        }
        _ => wifi::Configuration::AccessPoint(default_ap_config()),
    };

    wifi.set_configuration(&wifi_configuration)?;

    wifi.start()?;
    info!("Wifi started");

    let has_sta = matches!(
        wifi_configuration,
        wifi::Configuration::Client(_) | wifi::Configuration::Mixed(_, _)
    );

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
