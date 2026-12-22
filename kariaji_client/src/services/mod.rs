pub mod http_client;
pub mod http_server;
pub mod karnaugh;
pub mod rfid;
pub mod servo;
pub mod storage;
pub mod wifi;
pub mod ws_client;

use core::fmt;

use esp_idf_svc::hal::i2c::I2cDriver;
use sh1106::prelude::{GraphicsMode, I2cInterface};

use crate::services::http_client::HttpClientService;

use self::http_server::HttpServerService;
use self::karnaugh::KarnaughService;
use self::rfid::RfidService;
use self::servo::ServoService;
use self::storage::StorageService;
use self::wifi::WifiService;
use self::ws_client::WsClientService;

pub type OledDisplay = GraphicsMode<I2cInterface<I2cDriver<'static>>>;

pub struct Services {
    #[allow(dead_code)]
    pub wifi: WifiService,
    #[allow(dead_code)]
    pub http_server: HttpServerService,
    #[allow(dead_code)]
    pub http_client: HttpClientService,
    #[allow(dead_code)]
    pub storage: StorageService,
    #[allow(dead_code)]
    pub oled: OledDisplay,
    #[allow(dead_code)]
    pub servo: ServoService,
    #[allow(dead_code)]
    pub rfid: RfidService,
    #[allow(dead_code)]
    pub karnaugh: KarnaughService,
    #[allow(dead_code)]
    pub ws_client: WsClientService,
}

impl fmt::Debug for Services {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Services")
            .field("wifi", &self.wifi)
            .field("http_server", &self.http_server)
            .field("storage", &self.storage)
            .field("servo", &self.servo)
            .field("rfid", &self.rfid)
            .field("karnaugh", &self.karnaugh)
            .field("ws_client", &self.ws_client)
            .finish_non_exhaustive()
    }
}
