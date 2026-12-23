pub mod box_control;
pub mod connect_static;
pub mod game;
pub mod karnaugh;
pub mod led_test;
pub mod oled;
pub mod oled_ui;
pub mod rfid_test;
pub mod servo_test;
pub mod startup;

use enum_dispatch::enum_dispatch;

use self::box_control::BoxControlState;
use self::game::GameState;
use self::karnaugh::KarnaughState;
use self::led_test::LedTestState;
use self::oled::OledState;
use self::rfid_test::RfidTestState;
use self::servo_test::ServoTestState;
use crate::services::Services;
use crate::state::connect_static::ConnectStaticState;

const CAPACITY: usize = 10;
const COMMAND_QUEUE_CAPACITY: usize = 10;

#[derive(Debug)]
enum Slot {
    Occupied(StateDesc),
    Free { next_free: Option<u8> },
}

#[derive(Debug)]
pub struct StateManager {
    current_index: u8,
    commands: Commands,
    #[allow(dead_code)]
    pub resources: CommonResource,
    pub state_container: StateContainer,
}

impl StateManager {
    pub fn new(services: Services) -> Self {
        Self {
            current_index: 0,
            commands: Commands::default(),
            resources: CommonResource::new(services),
            state_container: StateContainer::default(),
        }
    }

    #[allow(dead_code)]
    #[inline]
    pub fn add_command(&mut self, command: Command) {
        self.commands.push_command(command);
    }

    #[allow(dead_code)]
    #[inline]
    pub fn remove_current_state(&mut self) {
        self.commands.remove_state(self.current_index);
    }

    #[allow(dead_code)]
    pub fn add_state(&mut self, state: State) -> Option<u8> {
        let was_empty = self.state_container.last_index.is_none();
        let idx = self.state_container.push_back_state(state);
        if was_empty {
            if let Some(i) = idx {
                self.current_index = i;
            }
        }
        idx
    }

    pub fn step(&mut self) -> bool {
        let curr = self.current_index as usize;
        let is_cycle_end = self.state_container.last_index.is_none()
            || Some(self.current_index) == self.state_container.last_index;

        let running_state = match &mut self.state_container.states[curr] {
            Slot::Occupied(s) => s.state.take(),
            Slot::Free { .. } => None,
        };

        let mut next_index = None;
        let ret = if let Some(mut state) = running_state {
            state.run(self);
            match &mut self.state_container.states[curr] {
                Slot::Occupied(s) => {
                    s.state = Some(state);
                    next_index = Some(s.next_state_index);
                }
                Slot::Free { .. } => unreachable!("Current slot became free while running"),
            }
            true
        } else {
            false
        };

        if let Some(i) = next_index {
            self.current_index = i;
        }

        if is_cycle_end {
            self.execute_commands();
        }

        ret
    }

    fn execute_commands(&mut self) {
        for command_idx in 0..self.commands.commands.len() {
            match std::mem::take(&mut self.commands.commands[command_idx]) {
                Some(Command::AddState(state)) => {
                    self.add_state(state);
                }
                Some(Command::RemoveState(state_idx)) => {
                    let next = self.state_container.remove_state_with_next(state_idx);
                    if self.current_index == state_idx {
                        self.current_index = next.unwrap_or(0);
                    }
                }
                None => {}
            }
        }
        self.commands.last_index = 0;
    }
}

#[derive(Debug)]
pub struct CommonResource {
    #[allow(dead_code)]
    pub services: Services,
}

impl CommonResource {
    pub fn new(services: Services) -> Self {
        Self { services }
    }
}

#[allow(dead_code)]
#[derive(Debug)]
pub enum Command {
    AddState(State),
    RemoveState(u8),
}

#[derive(Debug, Default)]
pub struct Commands {
    last_index: u8,
    commands: [Option<Command>; COMMAND_QUEUE_CAPACITY],
}

#[allow(dead_code)]
impl Commands {
    pub fn push_command(&mut self, command: Command) {
        assert!(
            (self.last_index as usize) < COMMAND_QUEUE_CAPACITY,
            "Command queue capacity exceeded"
        );
        self.commands[self.last_index as usize] = Some(command);
        self.last_index += 1;
    }

    pub fn add_state(&mut self, state: State) {
        self.push_command(Command::AddState(state));
    }

    pub fn remove_state(&mut self, idx: u8) {
        self.push_command(Command::RemoveState(idx));
    }
}

#[derive(Debug)]
pub struct StateContainer {
    last_index: Option<u8>,
    free_head: Option<u8>,
    states: [Slot; CAPACITY],
}

impl StateContainer {
    pub fn push_back_state(&mut self, state: State) -> Option<u8> {
        let new_idx = self.free_head?;
        let next_free = match &self.states[new_idx as usize] {
            Slot::Free { next_free } => *next_free,
            Slot::Occupied(_) => unreachable!("Corrupted free list: slot was occupied"),
        };
        self.free_head = next_free;

        let (next_state_index, prev_state_index) = if let Some(last_idx) = self.last_index {
            let last_state = match &mut self.states[last_idx as usize] {
                Slot::Occupied(s) => s,
                Slot::Free { .. } => unreachable!("last_index points to a free slot"),
            };
            let head_idx = last_state.next_state_index;
            last_state.next_state_index = new_idx;

            let first_state = match &mut self.states[head_idx as usize] {
                Slot::Occupied(s) => s,
                Slot::Free { .. } => unreachable!("last_index points to a free slot"),
            };

            first_state.prev_state_index = new_idx;

            (head_idx, last_idx)
        } else {
            (new_idx, new_idx)
        };

        self.states[new_idx as usize] = Slot::Occupied(StateDesc {
            _self_state_index: new_idx,
            prev_state_index,
            next_state_index,
            state: Some(state),
        });

        self.last_index = Some(new_idx);
        Some(new_idx)
    }

    fn remove_state_with_next(&mut self, index: u8) -> Option<u8> {
        let idx = index as usize;
        if idx >= CAPACITY {
            return None;
        }

        let (prev_idx, next_idx) = match &self.states[idx] {
            Slot::Occupied(s) => (s.prev_state_index, s.next_state_index),
            Slot::Free { .. } => return None,
        };

        let replacement_next = if next_idx == index {
            self.last_index = None;
            None
        } else {
            if let Slot::Occupied(prev) = &mut self.states[prev_idx as usize] {
                prev.next_state_index = next_idx;
            }
            if let Slot::Occupied(next) = &mut self.states[next_idx as usize] {
                next.prev_state_index = prev_idx;
            }

            if self.last_index == Some(index) {
                self.last_index = Some(prev_idx);
            }
            Some(next_idx)
        };

        self.states[idx] = Slot::Free {
            next_free: self.free_head,
        };
        self.free_head = Some(index);

        replacement_next
    }
}

impl Default for StateContainer {
    fn default() -> Self {
        Self {
            last_index: None,
            free_head: Some(0),
            states: std::array::from_fn(|i| Slot::Free {
                next_free: if i + 1 < CAPACITY {
                    Some((i + 1) as u8)
                } else {
                    None
                },
            }),
        }
    }
}

#[derive(Debug)]
struct StateDesc {
    _self_state_index: u8,
    prev_state_index: u8,
    next_state_index: u8,
    state: Option<State>,
}

#[derive(Debug, Default)]
pub struct InitialState;

impl StateTypeTrait for InitialState {
    fn run(&mut self, state_manager: &mut StateManager) {
        std::thread::sleep(std::time::Duration::from_millis(1000));
        if state_manager.resources.services.wifi.is_connected() {
            if let Err(err) = state_manager.resources.services.http_client.get_request() {
                log::error!("HTTP GET failed: {err:?}");
            }
        }
    }
}

#[enum_dispatch]
#[derive(Debug)]
pub enum State {
    #[allow(dead_code)]
    Initial(InitialState),
    Oled(OledState),
    ServoTest(ServoTestState),
    RfidTest(RfidTestState),
    ConnectStatic(ConnectStaticState),
    #[allow(dead_code)]
    Karnaugh(KarnaughState),
    #[allow(dead_code)]
    LedTest(LedTestState),
    #[allow(dead_code)]
    BoxControl(BoxControlState),
    Game(GameState),
}

#[enum_dispatch(State)]
#[allow(dead_code)]
pub trait StateTypeTrait {
    fn run(&mut self, state_manager: &mut StateManager);
}
