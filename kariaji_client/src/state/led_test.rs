use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use log::{info, warn};

use crate::{
    services::karnaugh::KarnaughBit,
    state::{StateManager, StateTypeTrait},
    utils::spawn_uart_line_reader,
};

#[derive(Debug, Clone, Copy)]
enum LedAction {
    On,
    Off,
    Toggle,
}

#[derive(Debug, Clone, Copy)]
enum LedCommand {
    Single { bit: KarnaughBit, action: LedAction },
    Pattern([bool; 4]),
    Status,
}

/// Interactive test state that lets you light up individual Karnaugh LEDs (A..D) and read input Y.
#[derive(Debug, Default)]
pub struct LedTestState {
    rx: Option<Receiver<LedCommand>>,
}

impl LedTestState {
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

        spawn_uart_line_reader("led-console", move |line| match parse_command(line) {
            Some(cmd) => tx.send(cmd).is_ok(),
            None => true,
        });
    }
}

impl StateTypeTrait for LedTestState {
    fn run(&mut self, state_manager: &mut StateManager) {
        self.ensure_started();

        let Some(rx) = &self.rx else {
            return;
        };

        let karnaugh = &mut state_manager.resources.services.karnaugh;
        while let Ok(cmd) = rx.try_recv() {
            let res = match cmd {
                LedCommand::Single { bit, action } => {
                    let (a, b, c, d) = karnaugh.bits();
                    let current = [a, b, c, d][bit as usize];
                    let next = match action {
                        LedAction::On => true,
                        LedAction::Off => false,
                        LedAction::Toggle => !current,
                    };
                    karnaugh.set_bit(bit, next)
                }
                LedCommand::Pattern([a, b, c, d]) => karnaugh.set_bits(a, b, c, d),
                LedCommand::Status => Ok(()),
            };

            match res {
                Ok(()) => {
                    std::thread::sleep(Duration::from_micros(50));
                    let (a, b, c, d) = karnaugh.bits();
                    let y = karnaugh.read_result();
                    info!(
                        "LedTest: A(32)={} B(33)={} C(23)={} D(4)={} | Y(34)={}",
                        u8::from(a),
                        u8::from(b),
                        u8::from(c),
                        u8::from(d),
                        u8::from(y)
                    );
                }
                Err(err) => warn!("LedTest GPIO error: {err:?}"),
            }
        }
    }
}

fn print_help() {
    info!("LedTest ready. Type which LED to light up and press Enter:");
    info!("  a | b | c | d          -> turn LED A/B/C/D ON (or 1..4 / gpio32,33,23,4)");
    info!("  <led> <on|off|1|0|t>   -> set or toggle a specific LED (e.g. `a off`, `b 1`)");
    info!("  <4 bits>               -> set all 4 LEDs at once (e.g. `1010`)");
    info!("  all | off              -> turn all 4 output LEDs ON or OFF");
    info!("  y | status             -> print current outputs (A..D) and input LED Y (GPIO34)");
}

fn parse_bit(token: &str) -> Option<KarnaughBit> {
    match token.to_ascii_lowercase().as_str() {
        "a" | "1" | "gpio32" | "32" => Some(KarnaughBit::A),
        "b" | "2" | "gpio33" | "33" => Some(KarnaughBit::B),
        "c" | "3" | "gpio23" | "23" => Some(KarnaughBit::C),
        "d" | "4" | "gpio4" | "4_out" => Some(KarnaughBit::D),
        _ => None,
    }
}

fn parse_action(token: &str) -> Option<LedAction> {
    match token.to_ascii_lowercase().as_str() {
        "on" | "1" | "high" => Some(LedAction::On),
        "off" | "0" | "low" => Some(LedAction::Off),
        "t" | "toggle" => Some(LedAction::Toggle),
        _ => None,
    }
}

fn parse_pattern(token: &str) -> Option<[bool; 4]> {
    let bytes = token.as_bytes();
    if bytes.len() != 4 || !bytes.iter().all(|b| *b == b'0' || *b == b'1') {
        return None;
    }
    Some([
        bytes[0] == b'1',
        bytes[1] == b'1',
        bytes[2] == b'1',
        bytes[3] == b'1',
    ])
}

fn parse_command(line: &str) -> Option<LedCommand> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    match parts.as_slice() {
        [] => None,
        ["help"] | ["?"] => {
            print_help();
            None
        }
        [single] => {
            let lower = single.to_ascii_lowercase();
            match lower.as_str() {
                "all" | "on" => Some(LedCommand::Pattern([true, true, true, true])),
                "none" | "off" | "clear" | "0" => {
                    Some(LedCommand::Pattern([false, false, false, false]))
                }
                "y" | "read" | "status" => Some(LedCommand::Status),
                _ => {
                    if let Some(pattern) = parse_pattern(&lower) {
                        Some(LedCommand::Pattern(pattern))
                    } else if let Some(bit) = parse_bit(&lower) {
                        Some(LedCommand::Single {
                            bit,
                            action: LedAction::On,
                        })
                    } else {
                        warn!("Unknown LED '{single}'. Use a/b/c/d, 1010, all, off, or help.");
                        None
                    }
                }
            }
        }
        [led, action_str] => {
            let Some(bit) = parse_bit(led) else {
                warn!("Unknown LED '{led}'. Use a, b, c, or d.");
                return None;
            };
            let Some(action) = parse_action(action_str) else {
                warn!("Unknown state '{action_str}'. Use on, off, 1, 0, or toggle.");
                return None;
            };
            Some(LedCommand::Single { bit, action })
        }
        _ => {
            warn!("Unrecognized command '{line}'. Example: `a`, `b off`, or `1010` (type `help`).");
            None
        }
    }
}

