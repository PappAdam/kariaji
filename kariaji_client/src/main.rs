mod services;
mod state;
mod system;
mod utils;

use esp_idf_svc::hal::i2c::{I2cConfig, I2cDriver};
use esp_idf_svc::hal::units::FromValueType;
use services::http_server::HttpServerService;
use services::karnaugh::KarnaughService;
use services::rfid::RfidService;
use services::servo::ServoService;
use services::storage::StorageService;
use services::wifi::WifiService;
use services::ws_client::WsClientService;
use services::{OledDisplay, Services};
use sh1106::Builder;
use state::StateManager;

use crate::services::http_client::HttpClientService;

const I2C_BAUDRATE_KHZ: u32 = 400;

pub fn main() -> anyhow::Result<()> {
    let sys = system::init()?;

    let storage = StorageService::new(sys.nvs.clone())?;
    let wifi = WifiService::new(sys.modem, sys.sys_loop, sys.nvs)?;
    let http_client = HttpClientService::start()?;
    let http_server = HttpServerService::new(wifi.clone(), http_client.clone());
    let ws_client = WsClientService::new();
    let i2c_config = I2cConfig::new()
        .baudrate(I2C_BAUDRATE_KHZ.kHz().into())
        .sda_enable_pullup(true)
        .scl_enable_pullup(true);

    let i2c = I2cDriver::new(sys.i2c0, sys.pins.gpio21, sys.pins.gpio22, &i2c_config)?;
    let oled: OledDisplay = Builder::new().connect_i2c(i2c).into();
    let servo = ServoService::start(sys.ledc, sys.pins.gpio18, sys.pins.gpio19)?;
    let rfid = RfidService::start(
        sys.spi2,
        sys.pins.gpio14,
        sys.pins.gpio13,
        sys.pins.gpio27,
        sys.pins.gpio26,
        sys.pins.gpio25,
    )?;
    let karnaugh = KarnaughService::start(
        sys.pins.gpio32,
        sys.pins.gpio33,
        sys.pins.gpio23,
        sys.pins.gpio4,
        sys.pins.gpio34,
    )?;
    let services = Services {
        wifi,
        http_server,
        storage,
        oled,
        servo,
        rfid,
        http_client,
        karnaugh,
        ws_client,
    };

    let mut state_manager = StateManager::new(services);
    // state_manager.add_state(state::State::Game(Default::default()));
    // state_manager.add_state(state::State::Initial(Default::default()));
    // state_manager.add_state(state::State::ConnectStatic(Default::default()));
    // state_manager.add_state(state::State::Oled(Default::default()));
    state_manager.add_state(state::State::ServoTest(Default::default()));
    // state_manager.add_state(state::State::RfidTest(Default::default()));
    // state_manager.add_state(state::State::Karnaugh(Default::default()));
    // state_manager.add_state(state::State::LedTest(Default::default()));
    // state_manager.add_state(state::State::BoxControl(Default::default()));

    loop {
        state_manager.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
