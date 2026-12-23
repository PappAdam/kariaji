use core::fmt;

use esp_idf_svc::hal::delay::Ets;
use esp_idf_svc::hal::gpio::{Input, InputPin, Level, Output, OutputPin, PinDriver, Pull};
use log::{info, warn};

const GATE_SETTLE_US: u32 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum KarnaughBit {
    A = 0,
    B = 1,
    C = 2,
    D = 3,
}

fn set_pin_level(pin: &mut PinDriver<'static, Output>, high: bool) -> anyhow::Result<()> {
    pin.set_level(if high { Level::High } else { Level::Low })?;
    Ok(())
}

/// Drives 4 Karnaugh input bits (A, B, C, D) onto external logic ICs and reads the 1-bit output Y.
pub struct KarnaughService {
    bit_a: PinDriver<'static, Output>,
    bit_b: PinDriver<'static, Output>,
    bit_c: PinDriver<'static, Output>,
    bit_d: PinDriver<'static, Output>,
    result: PinDriver<'static, Input>,
    bits: [bool; 4],
}

impl fmt::Debug for KarnaughService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KarnaughService")
            .field("bits", &self.bits)
            .finish_non_exhaustive()
    }
}

#[allow(dead_code)]
impl KarnaughService {
    pub fn start(
        pin_a: impl OutputPin + 'static,
        pin_b: impl OutputPin + 'static,
        pin_c: impl OutputPin + 'static,
        pin_d: impl OutputPin + 'static,
        pin_y: impl InputPin + 'static,
    ) -> anyhow::Result<Self> {
        let mut service = Self {
            bit_a: PinDriver::output(pin_a)?,
            bit_b: PinDriver::output(pin_b)?,
            bit_c: PinDriver::output(pin_c)?,
            bit_d: PinDriver::output(pin_d)?,
            result: PinDriver::input(pin_y, Pull::Floating)?,
            bits: [false; 4],
        };
        service.set_bits(false, false, false, false)?;
        info!("KarnaughService initialized (4 outputs + 1 input)");
        Ok(service)
    }

    pub fn set_bits(&mut self, a: bool, b: bool, c: bool, d: bool) -> anyhow::Result<()> {
        set_pin_level(&mut self.bit_a, a)?;
        set_pin_level(&mut self.bit_b, b)?;
        set_pin_level(&mut self.bit_c, c)?;
        set_pin_level(&mut self.bit_d, d)?;
        self.bits = [a, b, c, d];
        Ok(())
    }

    pub fn set_bit(&mut self, bit: KarnaughBit, high: bool) -> anyhow::Result<()> {
        match bit {
            KarnaughBit::A => set_pin_level(&mut self.bit_a, high)?,
            KarnaughBit::B => set_pin_level(&mut self.bit_b, high)?,
            KarnaughBit::C => set_pin_level(&mut self.bit_c, high)?,
            KarnaughBit::D => set_pin_level(&mut self.bit_d, high)?,
        }
        self.bits[bit as usize] = high;
        Ok(())
    }

    pub fn bits(&self) -> (bool, bool, bool, bool) {
        (self.bits[0], self.bits[1], self.bits[2], self.bits[3])
    }

    pub fn read_result(&self) -> bool {
        self.result.is_high()
    }

    /// Drives (A, B, C, D), waits for external gates to settle, and returns Y.
    pub fn eval(&mut self, a: bool, b: bool, c: bool, d: bool) -> anyhow::Result<bool> {
        self.set_bits(a, b, c, d)?;
        Ets::delay_us(GATE_SETTLE_US);
        Ok(self.read_result())
    }

    /// Checks all non-don't-care (A, B, C, D) bit combinations against the expected closure.
    /// Returning `None` skips the combination as a don't-care.
    pub fn check<F>(&mut self, mut expected_fn: F) -> anyhow::Result<bool>
    where
        F: FnMut(bool, bool, bool, bool) -> Option<bool>,
    {
        let mut passed = 0u8;
        let mut checked = 0u8;

        for bits in 0u8..16 {
            let a = (bits & 0b1000) != 0;
            let b = (bits & 0b0100) != 0;
            let c = (bits & 0b0010) != 0;
            let d = (bits & 0b0001) != 0;

            let Some(expected) = expected_fn(a, b, c, d) else {
                continue;
            };

            checked += 1;
            let actual = self.eval(a, b, c, d)?;

            if actual == expected {
                passed += 1;
            } else {
                warn!(
                    "Karnaugh mismatch for A={} B={} C={} D={}: got {}, expected {}",
                    u8::from(a),
                    u8::from(b),
                    u8::from(c),
                    u8::from(d),
                    u8::from(actual),
                    u8::from(expected)
                );
            }
        }

        self.set_bits(false, false, false, false)?;
        info!("Karnaugh check: {passed}/{checked} cases matched");
        Ok(checked > 0 && passed == checked)
    }
}
