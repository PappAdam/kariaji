use std::sync::mpsc::{self, Receiver};

use log::{info, warn};

use crate::{
    services::servo::ServoId,
    state::{StateManager, StateTypeTrait},
    utils::spawn_uart_line_reader,
};

const MAX_ANGLE_DEG: u8 = 180;

#[derive(Debug, Clone, Copy)]
enum ServoTarget {
    One(ServoId),
    Both,
}

#[derive(Debug, Clone, Copy)]
enum ServoCommand {
    SetAngle { target: ServoTarget, angle: u8 },
    Release(ServoTarget),
}

/// Non-blocking test state that reads `<servo> <angle>` commands from the serial console.
#[derive(Debug, Default)]
pub struct ServoTestState {
    rx: Option<Receiver<ServoCommand>>,
}

impl ServoTestState {
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self::default()
    }

    fn ensure_started(&mut self) {
        if self.rx.is_some() {
            return;
        }

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        print_help();

        spawn_uart_line_reader("servo-console", move |line| match parse_command(line) {
            Some(cmd) => tx.send(cmd).is_ok(),
            None => true,
        });
    }
}

impl StateTypeTrait for ServoTestState {
    fn run(&mut self, state_manager: &mut StateManager) {
        self.ensure_started();

        let Some(rx) = &self.rx else {
            return;
        };

        let servo = &mut state_manager.resources.services.servo;
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                ServoCommand::SetAngle {
                    target: ServoTarget::One(id),
                    angle,
                } => match servo.set_angle(id, angle) {
                    Ok(()) => info!("ServoTest ({}): angle = {angle} deg", servo_label(id)),
                    Err(err) => {
                        warn!(
                            "ServoTest ({}) failed at {angle} deg: {err:?}",
                            servo_label(id)
                        )
                    }
                },
                ServoCommand::SetAngle {
                    target: ServoTarget::Both,
                    angle,
                } => match servo.set_both_angles(angle, angle) {
                    Ok(()) => info!("ServoTest (both): angle = {angle} deg"),
                    Err(err) => warn!("ServoTest (both) failed at {angle} deg: {err:?}"),
                },
                ServoCommand::Release(ServoTarget::One(id)) => match servo.release(id) {
                    Ok(()) => info!("ServoTest ({}): released", servo_label(id)),
                    Err(err) => warn!("ServoTest ({}) release failed: {err:?}", servo_label(id)),
                },
                ServoCommand::Release(ServoTarget::Both) => match servo.release_all() {
                    Ok(()) => info!("ServoTest (both): released"),
                    Err(err) => warn!("ServoTest (both) release failed: {err:?}"),
                },
            }
        }
    }
}

fn servo_label(id: ServoId) -> &'static str {
    match id {
        ServoId::First => "1 / GPIO18",
        ServoId::Second => "2 / GPIO19",
    }
}

fn print_help() {
    info!("ServoTest ready. Type a command and press Enter:");
    info!("  1 <0..180>       -> set servo 1 (GPIO18)");
    info!("  2 <0..180>       -> set servo 2 (GPIO19)");
    info!("  both <0..180>    -> set both servos");
    info!("  release <1|2|all> -> stop PWM signal");
}

fn parse_target(token: &str) -> Option<ServoTarget> {
    match token.to_ascii_lowercase().as_str() {
        "1" | "first" | "gpio18" => Some(ServoTarget::One(ServoId::First)),
        "2" | "second" | "gpio19" => Some(ServoTarget::One(ServoId::Second)),
        "both" | "all" => Some(ServoTarget::Both),
        _ => None,
    }
}

fn parse_command(line: &str) -> Option<ServoCommand> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    match parts.as_slice() {
        [] => None,
        ["help"] | ["?"] => {
            print_help();
            None
        }
        ["release", target] => match parse_target(target) {
            Some(target) => Some(ServoCommand::Release(target)),
            None => {
                warn!("Unknown servo '{target}'. Use 1, 2, or all.");
                None
            }
        },
        [target, angle_str] => {
            let Some(target) = parse_target(target) else {
                warn!("Unknown servo '{target}'. Use 1, 2, or both.");
                return None;
            };
            let Ok(angle) = angle_str.parse::<u8>() else {
                warn!("Invalid angle '{angle_str}'. Enter an integer 0..=180.");
                return None;
            };
            if angle > MAX_ANGLE_DEG {
                warn!("Angle {angle} out of range. Enter 0..=180.");
                return None;
            }
            Some(ServoCommand::SetAngle { target, angle })
        }
        _ => {
            warn!("Unrecognized command '{line}'. Example: `1 90` or `2 45` (type `help`).");
            None
        }
    }
}
