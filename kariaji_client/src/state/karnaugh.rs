use std::time::Duration;

use log::{info, warn};

use crate::{
    state::{StateManager, StateTypeTrait},
    utils::Timer,
};

const CHECK_INTERVAL: Duration = Duration::from_secs(1);

/// Non-blocking state that periodically checks the Karnaugh puzzle via `KarnaughService`.
#[derive(Debug)]
#[allow(dead_code)]
pub struct KarnaughState {
    timer: Timer,
    started: bool,
    solved: bool,
}

impl Default for KarnaughState {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(dead_code)]
impl KarnaughState {
    pub fn new() -> Self {
        Self {
            timer: Timer::new(CHECK_INTERVAL),
            started: false,
            solved: false,
        }
    }

    pub fn expected_output(a: bool, b: bool, c: bool, d: bool) -> bool {
        !(!(a && b) || !(c && d))
    }
}

impl StateTypeTrait for KarnaughState {
    fn run(&mut self, state_manager: &mut StateManager) {
        if self.solved || (self.started && !self.timer.poll()) {
            return;
        }
        self.started = true;

        match state_manager
            .resources
            .services
            .karnaugh
            .check(|a, b, c, d| Some(Self::expected_output(a, b, c, d)))
        {
            Ok(true) => {
                self.solved = true;
                info!("Karnaugh puzzle solved!");
            }
            Ok(false) => {}
            Err(err) => warn!("Karnaugh check failed: {err:?}"),
        }
    }
}
