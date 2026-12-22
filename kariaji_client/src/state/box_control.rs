use std::time::Duration;

use log::{info, warn};

use crate::{
    services::servo::ServoId,
    state::{StateManager, StateTypeTrait},
    utils::Timer,
};

const SERVO_CLOSED_DEG: u8 = 60;
const SERVO_OPEN_DEG: u8 = 120;
const SERVO_SETTLE_TIME: Duration = Duration::from_millis(700);
const WS_RETRY_INTERVAL: Duration = Duration::from_secs(5);

/// Controls the puzzle box latch servo (GPIO18) and triggers opening when `BOX_OPEN_HASH` arrives via WebSocket.
#[derive(Debug)]
pub struct BoxControlState {
    initialized: bool,
    opened: bool,
    ws_retry_timer: Timer,
    ws_retry_started: bool,
}

impl Default for BoxControlState {
    fn default() -> Self {
        Self {
            initialized: false,
            opened: false,
            ws_retry_timer: Timer::new(WS_RETRY_INTERVAL),
            ws_retry_started: false,
        }
    }
}

impl StateTypeTrait for BoxControlState {
    fn run(&mut self, state_manager: &mut StateManager) {
        let services = &mut state_manager.resources.services;

        if !self.initialized {
            self.initialized = true;
            if let Err(err) = move_latch_and_release(&mut services.servo, SERVO_CLOSED_DEG) {
                warn!("BoxControl: failed to close latch on boot: {err:?}");
            } else {
                info!("BoxControl: latch initialized to closed ({SERVO_CLOSED_DEG} deg)");
            }
        }

        if services.wifi.is_connected() && (!self.ws_retry_started || self.ws_retry_timer.poll()) {
            self.ws_retry_started = true;
            if let Err(err) = services.ws_client.ensure_connected() {
                warn!("BoxControl: WebSocket connect failed: {err:?}");
            }
        }

        if services.ws_client.take_open_requested() && !self.opened {
            match move_latch_and_release(&mut services.servo, SERVO_OPEN_DEG) {
                Ok(()) => {
                    self.opened = true;
                    info!("BoxControl: latch opened ({SERVO_OPEN_DEG} deg)");
                }
                Err(err) => warn!("BoxControl: failed to open latch: {err:?}"),
            }
        }
    }
}

fn move_latch_and_release(
    servo: &mut crate::services::servo::ServoService,
    angle_deg: u8,
) -> anyhow::Result<()> {
    servo.set_angle(ServoId::First, angle_deg)?;
    std::thread::sleep(SERVO_SETTLE_TIME);
    servo.release(ServoId::First)?;
    Ok(())
}

