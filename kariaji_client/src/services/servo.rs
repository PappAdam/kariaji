use core::fmt;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use anyhow::{anyhow, ensure};
use esp_idf_svc::hal::gpio::OutputPin;
use esp_idf_svc::hal::ledc::config::{Resolution, TimerConfig};
use esp_idf_svc::hal::ledc::{LEDC, LedcChannel, LedcDriver, LedcTimer, LedcTimerDriver};
use esp_idf_svc::hal::units::FromValueType;
use log::{info, warn};

const SERVO_FREQ_HZ: u32 = 50;
const SERVO_PERIOD_US: u32 = 20_000;
const DEFAULT_MIN_PULSE_US: u32 = 600;
const DEFAULT_MAX_PULSE_US: u32 = 2400;
const MAX_ANGLE_DEG: u8 = 180;
const AUTO_RELEASE_DELAY: Duration = Duration::from_millis(500);
const RELEASE_THREAD_STACK_SIZE: usize = 3072;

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

    fn label(self) -> &'static str {
        match self {
            Self::First => "1 / GPIO18",
            Self::Second => "2 / GPIO19",
        }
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

struct ServoState {
    servos: [Sg90Channel; 2],
    release_at: [Option<Instant>; 2],
    shutdown: bool,
}

struct ServoShared {
    state: Mutex<ServoState>,
    condvar: Condvar,
}

/// Controls two SG90 hobby servos simultaneously via independent LEDC PWM channels,
/// automatically releasing PWM after moves so servos do not buzz or overheat at rest.
pub struct ServoService {
    shared: Arc<ServoShared>,
}

impl fmt::Debug for ServoService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut dbg = f.debug_struct("ServoService");
        if let Ok(guard) = self.shared.state.try_lock() {
            dbg.field("first_angle", &guard.servos[0].last_angle)
                .field("second_angle", &guard.servos[1].last_angle);
        }
        dbg.finish_non_exhaustive()
    }
}

impl Drop for ServoService {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.shared.state.lock() {
            guard.shutdown = true;
            self.shared.condvar.notify_all();
        }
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

        let shared = Arc::new(ServoShared {
            state: Mutex::new(ServoState {
                servos: [first, second],
                release_at: [None, None],
                shutdown: false,
            }),
            condvar: Condvar::new(),
        });

        let worker_shared = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("servo-release".into())
            .stack_size(RELEASE_THREAD_STACK_SIZE)
            .spawn(move || auto_release_loop(&worker_shared))?;

        info!(
            "ServoService started for 2 SG90 channels at {SERVO_FREQ_HZ} Hz (auto-release {} ms)",
            AUTO_RELEASE_DELAY.as_millis()
        );
        Ok(Self { shared })
    }

    pub fn set_angle(&mut self, id: ServoId, angle_deg: u8) -> anyhow::Result<()> {
        let mut guard = self.lock_state()?;
        let idx = id.index();
        guard.servos[idx].set_angle(angle_deg)?;
        guard.release_at[idx] = Some(Instant::now() + AUTO_RELEASE_DELAY);
        self.shared.condvar.notify_one();
        Ok(())
    }

    pub fn set_both_angles(&mut self, first_deg: u8, second_deg: u8) -> anyhow::Result<()> {
        let mut guard = self.lock_state()?;
        guard.servos[0].set_angle(first_deg)?;
        guard.servos[1].set_angle(second_deg)?;
        let deadline = Some(Instant::now() + AUTO_RELEASE_DELAY);
        guard.release_at = [deadline, deadline];
        self.shared.condvar.notify_one();
        Ok(())
    }

    pub fn set_pulse_us(&mut self, id: ServoId, pulse_us: u32) -> anyhow::Result<()> {
        let mut guard = self.lock_state()?;
        let idx = id.index();
        guard.servos[idx].set_pulse_us(pulse_us)?;
        guard.release_at[idx] = Some(Instant::now() + AUTO_RELEASE_DELAY);
        self.shared.condvar.notify_one();
        Ok(())
    }

    pub fn set_both_pulses_us(&mut self, first_us: u32, second_us: u32) -> anyhow::Result<()> {
        let mut guard = self.lock_state()?;
        guard.servos[0].set_pulse_us(first_us)?;
        guard.servos[1].set_pulse_us(second_us)?;
        let deadline = Some(Instant::now() + AUTO_RELEASE_DELAY);
        guard.release_at = [deadline, deadline];
        self.shared.condvar.notify_one();
        Ok(())
    }

    pub fn set_pulse_range(&mut self, id: ServoId, min_us: u32, max_us: u32) -> anyhow::Result<()> {
        self.lock_state()?.servos[id.index()].set_pulse_range(min_us, max_us)
    }

    pub fn release(&mut self, id: ServoId) -> anyhow::Result<()> {
        let mut guard = self.lock_state()?;
        let idx = id.index();
        guard.release_at[idx] = None;
        guard.servos[idx].release()
    }

    pub fn release_all(&mut self) -> anyhow::Result<()> {
        let mut guard = self.lock_state()?;
        guard.release_at = [None, None];
        guard.servos[0].release()?;
        guard.servos[1].release()?;
        Ok(())
    }

    pub fn angle(&self, id: ServoId) -> Option<u8> {
        self.shared
            .state
            .lock()
            .ok()
            .and_then(|guard| guard.servos[id.index()].last_angle)
    }

    fn lock_state(&self) -> anyhow::Result<std::sync::MutexGuard<'_, ServoState>> {
        self.shared
            .state
            .lock()
            .map_err(|_| anyhow!("ServoService lock poisoned"))
    }
}

fn auto_release_loop(shared: &ServoShared) {
    let Ok(mut guard) = shared.state.lock() else {
        return;
    };

    while !guard.shutdown {
        let now = Instant::now();
        let ids = [ServoId::First, ServoId::Second];

        for id in ids {
            let idx = id.index();
            if let Some(deadline) = guard.release_at[idx] {
                if now >= deadline {
                    guard.release_at[idx] = None;
                    if let Err(err) = guard.servos[idx].release() {
                        warn!("Servo ({}) auto-release failed: {err:?}", id.label());
                    } else {
                        info!("Servo ({}) auto-released", id.label());
                    }
                }
            }
        }

        let next_deadline = guard.release_at.into_iter().flatten().min();
        guard = match next_deadline {
            Some(deadline) => {
                let wait = deadline.saturating_duration_since(Instant::now());
                if wait.is_zero() {
                    continue;
                }
                match shared.condvar.wait_timeout(guard, wait) {
                    Ok((g, _)) => g,
                    Err(_) => return,
                }
            }
            None => match shared.condvar.wait(guard) {
                Ok(g) => g,
                Err(_) => return,
            },
        };
    }
}
