use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::gpio::Pins;
use esp_idf_svc::hal::i2c::I2C0;
use esp_idf_svc::hal::ledc::LEDC;
use esp_idf_svc::hal::modem::Modem;
use esp_idf_svc::hal::peripherals::Peripherals;
use esp_idf_svc::hal::spi::SPI2;
use esp_idf_svc::nvs::EspDefaultNvsPartition;

pub struct SystemContext {
    pub modem: Modem<'static>,
    pub i2c0: I2C0<'static>,
    pub spi2: SPI2<'static>,
    pub ledc: LEDC,
    pub pins: Pins,
    pub sys_loop: EspSystemEventLoop,
    pub nvs: EspDefaultNvsPartition,
}

pub fn init() -> anyhow::Result<SystemContext> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    let peripherals = Peripherals::take()?;
    let sys_loop = EspSystemEventLoop::take()?;
    let nvs = EspDefaultNvsPartition::take()?;

    Ok(SystemContext {
        modem: peripherals.modem,
        i2c0: peripherals.i2c0,
        spi2: peripherals.spi2,
        ledc: peripherals.ledc,
        pins: peripherals.pins,
        sys_loop,
        nvs,
    })
}
