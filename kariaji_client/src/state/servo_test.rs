use std::time::Duration;

use log::{info, warn};

use crate::{
    services::servo::ServoId,
    state::{StateManager, StateTypeTrait},
    utils::Timer,
};

const STEP_INTERVAL: Duration = Duration::from_secs(1);
const TEST_ANGLES_DEG: [u8; 4] = [0, 90, 180, 90];

/// Non-blocking test state that sweeps the SG90 servo on GPIO18 (`ServoId::First`).
#[derive(Debug)]
pub struct ServoTestState {
    timer: Timer,
    step_index: usize,
    started: bool,
}

impl Default for ServoTestState {
    fn default() -> Self {
        Self::new()
    }
}

impl ServoTestState {
    pub fn new() -> Self {
        Self {
            timer: Timer::new(STEP_INTERVAL),
            step_index: 0,
            started: false,
        }
    }
}

impl StateTypeTrait for ServoTestState {
    fn run(&mut self, state_manager: &mut StateManager) {
        if self.started && !self.timer.poll() {
            return;
        }
        self.started = true;

        let angle = TEST_ANGLES_DEG[self.step_index];
        match state_manager
            .resources
            .services
            .servo
            .set_angle(ServoId::First, angle)
        {
            Ok(()) => info!("ServoTest (GPIO18): angle = {angle} deg"),
            Err(err) => warn!("ServoTest (GPIO18) failed at {angle} deg: {err:?}"),
        }

        match state_manager
            .resources
            .services
            .servo
            .set_angle(ServoId::Second, angle)
        {
            Ok(()) => info!("ServoTest (GPIO18): angle = {angle} deg"),
            Err(err) => warn!("ServoTest (GPIO18) failed at {angle} deg: {err:?}"),
        }

        self.step_index = (self.step_index + 1) % TEST_ANGLES_DEG.len();
    }
}
