use core::fmt;
use std::time::Duration;

use anyhow::anyhow;
use esp_idf_svc::hal::gpio::{InputPin, Output, OutputPin, PinDriver};
use esp_idf_svc::hal::spi::config::{Config as SpiConfig, DriverConfig};
use esp_idf_svc::hal::spi::{Operation, SPI2, SpiDeviceDriver, SpiSingleDeviceDriver};
use esp_idf_svc::hal::units::FromValueType;
use log::{info, warn};
use mfrc522::comm::blocking::spi::{DummyDelay, SpiInterface};
use mfrc522::{Initialized, Mfrc522};

const SPI_BAUDRATE_MHZ: u32 = 1;
const VERSION_REG_READ_CMD: u8 = (0x37 << 1) | 0x80;

type RfidSpi = SpiInterface<SpiSingleDeviceDriver<'static>, DummyDelay>;

#[derive(Debug)]
#[allow(dead_code)]
pub struct RfidCard {
    pub uid: Vec<u8>,
    pub picc_type: mfrc522::Type,
}

#[allow(dead_code)]
impl RfidCard {
    pub fn uid_hex(&self) -> String {
        self.uid
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(":")
    }
}

enum RfidState {
    Uninitialized(SpiSingleDeviceDriver<'static>),
    Ready(Mfrc522<RfidSpi, Initialized>),
    Failed,
}

/// Manages an MFRC522 (RC522) RFID reader over SPI2.
pub struct RfidService {
    state: RfidState,
    _rst: PinDriver<'static, Output>,
}

impl fmt::Debug for RfidService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RfidService")
            .field("ready", &matches!(self.state, RfidState::Ready(_)))
            .finish_non_exhaustive()
    }
}

#[allow(dead_code)]
impl RfidService {
    pub fn start(
        spi: SPI2<'static>,
        sck: impl OutputPin + 'static,
        mosi: impl OutputPin + 'static,
        miso: impl InputPin + 'static,
        cs: impl OutputPin + 'static,
        rst: impl OutputPin + 'static,
    ) -> anyhow::Result<Self> {
        let mut rst_pin = PinDriver::output(rst)?;
        rst_pin.set_low()?;
        std::thread::sleep(Duration::from_millis(5));
        rst_pin.set_high()?;
        std::thread::sleep(Duration::from_millis(50));

        let spi_config = SpiConfig::new().baudrate(SPI_BAUDRATE_MHZ.MHz().into());
        let spi_device = SpiDeviceDriver::new_single(
            spi,
            sck,
            mosi,
            Some(miso),
            Some(cs),
            &DriverConfig::new(),
            &spi_config,
        )?;

        let mut service = Self {
            state: RfidState::Uninitialized(spi_device),
            _rst: rst_pin,
        };

        if let Err(err) = service.ensure_initialized() {
            warn!("RC522 init failed (check SPI2 wiring and 3.3V power): {err:?}");
        }

        Ok(service)
    }

    pub fn is_ready(&self) -> bool {
        matches!(self.state, RfidState::Ready(_))
    }

    pub fn version(&mut self) -> anyhow::Result<Option<u8>> {
        if !self.ensure_initialized()? {
            return Ok(None);
        }
        let RfidState::Ready(reader) = &mut self.state else {
            return Ok(None);
        };
        let ver = reader
            .version()
            .map_err(|err| anyhow!("RC522 version read failed: {err:?}"))?;
        Ok(Some(ver))
    }

    /// Polls for a nearby PICC (ISO 14443-A) card/tag and returns its UID when present.
    pub fn poll_card(&mut self) -> anyhow::Result<Option<RfidCard>> {
        if !self.ensure_initialized()? {
            return Ok(None);
        }
        let RfidState::Ready(reader) = &mut self.state else {
            return Ok(None);
        };

        let atqa = match reader.wupa() {
            Ok(atqa) => atqa,
            Err(mfrc522::Error::Timeout) => return Ok(None),
            Err(err) => return Err(anyhow!("RC522 WUPA failed: {err:?}")),
        };

        let uid = match reader.select(&atqa) {
            Ok(uid) => uid,
            Err(mfrc522::Error::Timeout) => return Ok(None),
            Err(err) => return Err(anyhow!("RC522 select failed: {err:?}")),
        };

        let card = RfidCard {
            uid: uid.as_bytes().to_vec(),
            picc_type: uid.get_type(),
        };

        let _ = reader.hlta();
        let _ = reader.stop_crypto1();

        Ok(Some(card))
    }

    fn ensure_initialized(&mut self) -> anyhow::Result<bool> {
        if matches!(self.state, RfidState::Ready(_)) {
            return Ok(true);
        }
        if matches!(self.state, RfidState::Failed) {
            return Ok(false);
        }

        let RfidState::Uninitialized(mut spi) =
            std::mem::replace(&mut self.state, RfidState::Failed)
        else {
            return Ok(false);
        };

        // Probe VersionReg before calling mfrc522::init() because SoftReset loops until
        // CommandReg.PowerDown clears, which hangs if MISO floats high when disconnected.
        let mut probe = [VERSION_REG_READ_CMD, 0x00];
        if let Err(err) = spi.transaction(&mut [Operation::TransferInPlace(&mut probe)]) {
            self.state = RfidState::Uninitialized(spi);
            return Err(err.into());
        }

        let version = probe[1];
        if version == 0x00 || version == 0xFF {
            self.state = RfidState::Uninitialized(spi);
            warn!(
                "RC522 not detected on SPI2 (VersionReg=0x{version:02x}); check SCK=GPIO14, MOSI=GPIO13, MISO=GPIO27, CS=GPIO26, RST=GPIO25, VCC=3.3V"
            );
            return Ok(false);
        }

        match Mfrc522::new(SpiInterface::new(spi)).init() {
            Ok(reader) => {
                info!("RC522 RFID reader initialized (VersionReg=0x{version:02x})");
                self.state = RfidState::Ready(reader);
                Ok(true)
            }
            Err(err) => Err(anyhow!("RC522 init error: {err:?}")),
        }
    }
}
