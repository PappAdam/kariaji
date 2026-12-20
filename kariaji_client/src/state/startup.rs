use crate::{
    state::{StateManager, StateTypeTrait},
    utils::Timer,
};

pub struct StartupState {
    timer: Timer,
}

impl StateTypeTrait for StartupState {
    fn run(&mut self, state_manager: &mut StateManager) {}
}
