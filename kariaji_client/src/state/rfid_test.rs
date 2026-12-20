use std::time::Duration;

use log::{info, warn};

use crate::{
    state::{StateManager, StateTypeTrait},
    utils::Timer,
};

const POLL_INTERVAL: Duration = Duration::from_millis(250);

/// Non-blocking test state that polls the RC522 reader and logs card UIDs to the console.
#[derive(Debug)]
pub struct RfidTestState {
    timer: Timer,
    last_uid: Option<Vec<u8>>,
    started: bool,
}

impl Default for RfidTestState {
    fn default() -> Self {
        Self::new()
    }
}

impl RfidTestState {
    pub fn new() -> Self {
        Self {
            timer: Timer::new(POLL_INTERVAL),
            last_uid: None,
            started: false,
        }
    }
}

impl StateTypeTrait for RfidTestState {
    fn run(&mut self, state_manager: &mut StateManager) {
        if self.started && !self.timer.poll() {
            return;
        }
        self.started = true;

        let rfid = &mut state_manager.resources.services.rfid;
        if !rfid.is_ready() {
            return;
        }

        match rfid.poll_card() {
            Ok(Some(card)) => {
                if self.last_uid.as_deref() != Some(card.uid.as_slice()) {
                    info!(
                        "RfidTest: detected card UID = {} (bytes = {:?}, type = {:?})",
                        card.uid_hex(),
                        card.uid,
                        card.picc_type
                    );
                    self.last_uid = Some(card.uid);
                }
            }
            Ok(None) => {
                self.last_uid = None;
            }
            Err(err) => {
                warn!("RfidTest: poll failed: {err:?}");
            }
        }
    }
}

