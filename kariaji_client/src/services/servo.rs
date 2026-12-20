use core::fmt;

use anyhow::ensure;
use esp_idf_svc::hal::gpio::OutputPin;
use esp_idf_svc::hal::ledc::config::{Resolution, TimerConfig};
use esp_idf_svc::hal::ledc::{LEDC, LedcChannel, LedcDriver, LedcTimer, LedcTimerDriver};
use esp_idf_svc::hal::units::FromValueType;
use log::info;

const SERVO_FREQ_HZ: u32 = 50;
const SERVO_PERIOD_US: u32 = 20_000;
const DEFAULT_MIN_PULSE_US: u32 = 600;
const DEFAULT_MAX_PULSE_US: u32 = 2400;
const MAX_ANGLE_DEG: u8 = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ServoId {
    First = 0,
    Second = 1,
}

impl ServoId {
    fn index(self) -> usize {
        self as usize
    }
}

struct Sg90Channel {
    driver: LedcDriver<'static>,
    min_us: u32,
    max_us: u32,
    last_angle: Option<u8>,
}

impl Sg90Channel {
    fn new<T, C>(timer: T, channel: C, pin: impl OutputPin + 'static) -> anyhow::Result<Self>
    where
        T: LedcTimer + 'static,
        C: LedcChannel<SpeedMode = T::SpeedMode> + 'static,
    {
        let timer_config = TimerConfig::new()
            .frequency(SERVO_FREQ_HZ.Hz().into())
            .resolution(Resolution::Bits14);
        let timer_driver = LedcTimerDriver::new(timer, &timer_config)?;
        let driver = LedcDriver::new(channel, timer_driver, pin)?;

        Ok(Self {
            driver,
            min_us: DEFAULT_MIN_PULSE_US,
            max_us: DEFAULT_MAX_PULSE_US,
            last_angle: None,
        })
    }

    fn set_pulse_us(&mut self, pulse_us: u32) -> anyhow::Result<()> {
        ensure!(
            pulse_us <= SERVO_PERIOD_US,
            "Pulse width {pulse_us} us exceeds 20 ms servo period"
        );
        let duty = (self.driver.get_max_duty() * pulse_us) / SERVO_PERIOD_US;
        self.driver.set_duty(duty)?;
        Ok(())
    }

    fn set_angle(&mut self, angle_deg: u8) -> anyhow::Result<()> {
        let clamped = angle_deg.min(MAX_ANGLE_DEG);
        let pulse_us = self.min_us
            + ((self.max_us - self.min_us) * u32::from(clamped)) / u32::from(MAX_ANGLE_DEG);
        self.set_pulse_us(pulse_us)?;
        self.last_angle = Some(clamped);
        Ok(())
    }

    fn set_pulse_range(&mut self, min_us: u32, max_us: u32) -> anyhow::Result<()> {
        ensure!(
            min_us < max_us && max_us <= SERVO_PERIOD_US,
            "Invalid SG90 pulse range {min_us}..={max_us} us"
        );
        self.min_us = min_us;
        self.max_us = max_us;
        Ok(())
    }

    fn release(&mut self) -> anyhow::Result<()> {
        self.driver.set_duty(0)?;
        Ok(())
    }
}

/// Controls two SG90 hobby servos simultaneously via independent LEDC PWM channels.
pub struct ServoService {
    servos: [Sg90Channel; 2],
}

impl fmt::Debug for ServoService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServoService")
            .field("first_angle", &self.servos[0].last_angle)
            .field("second_angle", &self.servos[1].last_angle)
            .finish_non_exhaustive()
    }
}

#[allow(dead_code)]
impl ServoService {
    pub fn start(
        ledc: LEDC,
        pin_first: impl OutputPin + 'static,
        pin_second: impl OutputPin + 'static,
    ) -> anyhow::Result<Self> {
        let first = Sg90Channel::new(ledc.timer0, ledc.channel0, pin_first)?;
        let second = Sg90Channel::new(ledc.timer1, ledc.channel1, pin_second)?;

        info!("ServoService started for 2 SG90 channels at {SERVO_FREQ_HZ} Hz");
        Ok(Self {
            servos: [first, second],
        })
    }

    pub fn set_angle(&mut self, id: ServoId, angle_deg: u8) -> anyhow::Result<()> {
        self.servos[id.index()].set_angle(angle_deg)
    }

    pub fn set_both_angles(&mut self, first_deg: u8, second_deg: u8) -> anyhow::Result<()> {
        self.servos[0].set_angle(first_deg)?;
        self.servos[1].set_angle(second_deg)?;
        Ok(())
    }

    pub fn set_pulse_us(&mut self, id: ServoId, pulse_us: u32) -> anyhow::Result<()> {
        self.servos[id.index()].set_pulse_us(pulse_us)
    }

    pub fn set_both_pulses_us(&mut self, first_us: u32, second_us: u32) -> anyhow::Result<()> {
        self.servos[0].set_pulse_us(first_us)?;
        self.servos[1].set_pulse_us(second_us)?;
        Ok(())
    }

    pub fn set_pulse_range(&mut self, id: ServoId, min_us: u32, max_us: u32) -> anyhow::Result<()> {
        self.servos[id.index()].set_pulse_range(min_us, max_us)
    }

    pub fn release(&mut self, id: ServoId) -> anyhow::Result<()> {
        self.servos[id.index()].release()
    }

    pub fn release_all(&mut self) -> anyhow::Result<()> {
        self.servos[0].release()?;
        self.servos[1].release()?;
        Ok(())
    }

    pub fn angle(&self, id: ServoId) -> Option<u8> {
        self.servos[id.index()].last_angle
    }
}
