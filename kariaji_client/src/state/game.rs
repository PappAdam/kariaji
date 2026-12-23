use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use log::{info, warn};

use crate::{
    services::{Services, servo::ServoId},
    state::{
        StateManager, StateTypeTrait,
        oled_ui::{RFID_MESSAGES, draw_encryption_code, draw_wrapped_message},
    },
    utils::{Timer, spawn_uart_line_reader},
};

const ENCRYPTION_KEY_CODE: &str = env!("ENCRYPTION_KEY_CODE");
const BACKUP_RFID_UID: &str = env!("BACKUP_RFID_UID");
const KARNAUGH_SKIP_RFID_UID: &str = env!("KARNAUGH_SKIP_RFID_UID");

const SERVO1_CLOSED_DEG: u8 = 0;
const SERVO1_OPEN_DEG: u8 = 60;
const SERVO2_CLOSED_DEG: u8 = 50;
const SERVO2_OPEN_DEG: u8 = 90;

const DEFAULT_KARNAUGH_STEP_MS: u64 = 300;
const MIN_KARNAUGH_STEP_MS: u64 = 10;
const MAX_KARNAUGH_STEP_MS: u64 = 5000;

const RFID_POLL_INTERVAL: Duration = Duration::from_millis(250);
const WS_RETRY_INTERVAL: Duration = Duration::from_secs(5);
const OLED_RETRY_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KarnaughStage {
    /// Digits 0..=9, output 1 iff >= 5 (5..=9); 10..=15 don't-care.
    Puzzle1,
    /// Digits 0..=11, output 1 iff in {1, 2, 3, 8}; 12..=15 don't-care.
    Puzzle2,
    Done,
}

impl KarnaughStage {
    fn max_pattern(self) -> Option<u8> {
        match self {
            Self::Puzzle1 | Self::Puzzle2 => Some(15),
            Self::Done => None,
        }
    }

    fn expected(self, bits: u8) -> Option<bool> {
        match self {
            Self::Puzzle1 if bits <= 9 => Some(bits >= 5),
            Self::Puzzle2 if bits <= 11 => Some(matches!(bits, 1 | 2 | 3 | 8)),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Puzzle1 => "Puzzle 1 (0..=9, >=5)",
            Self::Puzzle2 => "Puzzle 2 (0..=11, {1,2,3,8})",
            Self::Done => "Done",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OledMode {
    EncryptionCode,
    Message(usize),
}

#[derive(Debug, Clone, Copy)]
enum GameCommand {
    Next,
    Status,
    Pause,
    Resume,
    Step,
    Speed(u64),
    Open,
}

/// Main ESP32 game state orchestrating both Karnaugh puzzles, Wi-Fi/HTTP server activation,
/// WebSocket box-opening, backup RFID override, OLED rendering, and serial monitor controls.
#[derive(Debug)]
pub struct GameState {
    initialized: bool,
    cmd_rx: Option<Receiver<GameCommand>>,

    karnaugh_stage: KarnaughStage,
    current_pattern: u8,
    pass_checked: u8,
    pass_matched: u8,
    puzzle2_checked: u8,
    puzzle2_matched: u8,
    paused: bool,
    karnaugh_timer: Timer,

    front_latch_opened: bool,
    box_opened: bool,

    oled_enabled: bool,
    oled_initialized: bool,
    oled_init_attempted: bool,
    oled_dirty: bool,
    oled_mode: OledMode,
    oled_retry_timer: Timer,

    rfid_timer: Timer,
    rfid_started: bool,
    rfid_last_uid: Option<Vec<u8>>,
    next_message_idx: usize,

    ws_retry_timer: Timer,
    ws_retry_started: bool,
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}

impl GameState {
    pub fn new() -> Self {
        Self {
            initialized: false,
            cmd_rx: None,

            karnaugh_stage: KarnaughStage::Puzzle1,
            current_pattern: 0,
            pass_checked: 0,
            pass_matched: 0,
            puzzle2_checked: 0,
            puzzle2_matched: 0,
            paused: false,
            karnaugh_timer: Timer::new(Duration::from_millis(DEFAULT_KARNAUGH_STEP_MS)),

            front_latch_opened: false,
            box_opened: false,

            oled_enabled: false,
            oled_initialized: false,
            oled_init_attempted: false,
            oled_dirty: false,
            oled_mode: OledMode::EncryptionCode,
            oled_retry_timer: Timer::new(OLED_RETRY_INTERVAL),

            rfid_timer: Timer::new(RFID_POLL_INTERVAL),
            rfid_started: false,
            rfid_last_uid: None,
            next_message_idx: 0,

            ws_retry_timer: Timer::new(WS_RETRY_INTERVAL),
            ws_retry_started: false,
        }
    }

    fn ensure_initialized(&mut self, services: &mut Services) {
        if self.initialized {
            return;
        }
        self.initialized = true;

        if let Err(err) = services
            .servo
            .set_both_angles(SERVO1_CLOSED_DEG, SERVO2_CLOSED_DEG)
        {
            warn!("GameState: failed to close servos on boot: {err:?}");
        } else {
            info!(
                "GameState: servos closed on boot (servo1={SERVO1_CLOSED_DEG} deg, servo2={SERVO2_CLOSED_DEG} deg)"
            );
        }

        let (tx, rx) = mpsc::channel();
        self.cmd_rx = Some(rx);
        print_help();

        spawn_uart_line_reader("game-console", move |line| match parse_command(line) {
            Some(cmd) => tx.send(cmd).is_ok(),
            None => true,
        });

        self.drive_current_pattern(services);
        self.karnaugh_timer.reset();
        info!(
            "GameState: started {} (step={} ms)",
            self.karnaugh_stage.label(),
            self.karnaugh_timer.duration().as_millis()
        );
    }

    fn process_commands(&mut self, services: &mut Services) {
        let mut cmds = Vec::new();
        if let Some(rx) = &self.cmd_rx {
            while let Ok(cmd) = rx.try_recv() {
                cmds.push(cmd);
            }
        }

        for cmd in cmds {
            match cmd {
                GameCommand::Next => self.handle_next(services),
                GameCommand::Status => self.log_status(services),
                GameCommand::Pause => {
                    if self.karnaugh_stage == KarnaughStage::Done {
                        info!("Karnaugh puzzles are already done.");
                    } else {
                        self.paused = true;
                        info!(
                            "Karnaugh sweep paused at {} pattern {} ({:04b})",
                            self.karnaugh_stage.label(),
                            self.current_pattern,
                            self.current_pattern
                        );
                    }
                }
                GameCommand::Resume => {
                    if self.karnaugh_stage == KarnaughStage::Done {
                        info!("Karnaugh puzzles are already done.");
                    } else {
                        self.paused = false;
                        self.karnaugh_timer.reset();
                        info!("Karnaugh sweep resumed");
                    }
                }
                GameCommand::Step => {
                    if self.karnaugh_stage == KarnaughStage::Done {
                        info!("Karnaugh puzzles are already done.");
                    } else if !self.paused {
                        info!("Karnaugh is running; send 'pause' first to step manually.");
                    } else {
                        self.step_karnaugh(services, true);
                    }
                }
                GameCommand::Speed(ms) => {
                    let clamped = ms.clamp(MIN_KARNAUGH_STEP_MS, MAX_KARNAUGH_STEP_MS);
                    self.karnaugh_timer
                        .set_duration(Duration::from_millis(clamped));
                    info!("Karnaugh step interval set to {clamped} ms");
                }
                GameCommand::Open => {
                    if self.box_opened {
                        info!("Box is already open.");
                    } else {
                        info!("Serial command: force-opening box");
                        self.open_box_fully(services);
                    }
                }
            }
        }
    }

    fn handle_next(&mut self, services: &mut Services) {
        self.advance_karnaugh(services, "Serial override");
    }

    fn advance_karnaugh(&mut self, services: &mut Services, source: &str) {
        match self.karnaugh_stage {
            KarnaughStage::Puzzle1 => {
                info!("{source}: marking Puzzle 1 solved");
                self.complete_puzzle1(services);
            }
            KarnaughStage::Puzzle2 => {
                info!("{source}: marking Puzzle 2 solved");
                self.complete_puzzle2(services);
            }
            KarnaughStage::Done => {
                info!("Both Karnaugh puzzles are already solved.");
            }
        }
    }

    fn log_status(&self, services: &Services) {
        let total = self
            .karnaugh_stage
            .max_pattern()
            .map(|m| m + 1)
            .unwrap_or(0);
        let oled_mode = match self.oled_mode {
            OledMode::EncryptionCode => "EncryptionCode".to_owned(),
            OledMode::Message(idx) => format!("Message({idx})"),
        };
        info!(
            "Status | karnaugh={} pattern={}/{total} matched={}/{} paused={} step={}ms | wifi_started={} wifi_connected={} sta_ip={:?} | http_server={} ws_connected={} | front_latch={} box_open={} | oled_enabled={} oled_init={} oled_mode={oled_mode}",
            self.karnaugh_stage.label(),
            self.current_pattern,
            self.pass_matched,
            self.pass_checked,
            self.paused,
            self.karnaugh_timer.duration().as_millis(),
            services.wifi.is_started(),
            services.wifi.is_connected(),
            services.wifi.sta_ip(),
            services.http_server.is_started(),
            services.ws_client.is_connected(),
            self.front_latch_opened,
            self.box_opened,
            self.oled_enabled,
            self.oled_initialized,
        );
    }

    fn drive_current_pattern(&self, services: &mut Services) {
        let bits = self.current_pattern;
        let a = (bits & 0b1000) != 0;
        let b = (bits & 0b0100) != 0;
        let c = (bits & 0b0010) != 0;
        let d = (bits & 0b0001) != 0;
        if let Err(err) = services.karnaugh.set_bits(a, b, c, d) {
            warn!("GameState: failed to set Karnaugh bits for {bits:04b}: {err:?}");
        }
    }

    fn turn_off_karnaugh_leds(&self, services: &mut Services) {
        if let Err(err) = services.karnaugh.set_bits(false, false, false, false) {
            warn!("GameState: failed to turn off Karnaugh LEDs: {err:?}");
        }
    }

    fn step_karnaugh(&mut self, services: &mut Services, verbose: bool) {
        let Some(max_pattern) = self.karnaugh_stage.max_pattern() else {
            return;
        };

        let bits = self.current_pattern;
        let a = u8::from((bits & 0b1000) != 0);
        let b = u8::from((bits & 0b0100) != 0);
        let c = u8::from((bits & 0b0010) != 0);
        let d = u8::from((bits & 0b0001) != 0);
        let actual = services.karnaugh.read_result();

        match self.karnaugh_stage.expected(bits) {
            Some(expected) => {
                self.pass_checked += 1;
                if actual == expected {
                    self.pass_matched += 1;
                }

                if verbose || actual != expected {
                    if actual == expected {
                        info!(
                            "Karnaugh [{}] {bits:2} ({a}{b}{c}{d}) | Y={} (expected {}) OK",
                            self.karnaugh_stage.label(),
                            u8::from(actual),
                            u8::from(expected)
                        );
                    } else {
                        warn!(
                            "Karnaugh [{}] {bits:2} ({a}{b}{c}{d}) | Y={} (expected {}) MISMATCH",
                            self.karnaugh_stage.label(),
                            u8::from(actual),
                            u8::from(expected)
                        );
                    }
                }
            }
            None => {
                if verbose {
                    info!(
                        "Karnaugh [{}] {bits:2} ({a}{b}{c}{d}) | Y={} (don't-care)",
                        self.karnaugh_stage.label(),
                        u8::from(actual)
                    );
                }
            }
        }

        if self.karnaugh_stage == KarnaughStage::Puzzle1 {
            if let Some(p2_expected) = KarnaughStage::Puzzle2.expected(bits) {
                self.puzzle2_checked += 1;
                if actual == p2_expected {
                    self.puzzle2_matched += 1;
                }
            }
        }

        if bits >= max_pattern {
            if self.karnaugh_stage == KarnaughStage::Puzzle1 {
                info!(
                    "Karnaugh pass complete [{}]: {}/{} matched (Puzzle 2: {}/{})",
                    self.karnaugh_stage.label(),
                    self.pass_matched,
                    self.pass_checked,
                    self.puzzle2_matched,
                    self.puzzle2_checked
                );
                if self.pass_checked > 0 && self.pass_matched == self.pass_checked {
                    self.complete_puzzle1(services);
                    return;
                }
                if self.puzzle2_checked > 0 && self.puzzle2_matched == self.puzzle2_checked {
                    info!(
                        "Karnaugh Puzzle 2 detected directly! Activating Wi-Fi/HTTP server and jumping to Puzzle 2 completion."
                    );
                    self.activate_network(services);
                    self.complete_puzzle2(services);
                    return;
                }
            } else {
                info!(
                    "Karnaugh pass complete [{}]: {}/{} matched",
                    self.karnaugh_stage.label(),
                    self.pass_matched,
                    self.pass_checked
                );
                if self.pass_checked > 0 && self.pass_matched == self.pass_checked {
                    self.complete_puzzle2(services);
                    return;
                }
            }

            self.pass_checked = 0;
            self.pass_matched = 0;
            self.puzzle2_checked = 0;
            self.puzzle2_matched = 0;
            self.current_pattern = 0;
        } else {
            self.current_pattern += 1;
        }

        self.drive_current_pattern(services);
    }

    fn activate_network(&self, services: &mut Services) {
        if let Err(err) = services.wifi.activate() {
            warn!("GameState: failed to activate Wi-Fi: {err:?}");
        }
        if let Err(err) = services.http_server.ensure_started() {
            warn!("GameState: failed to start HTTP server: {err:?}");
        }
    }

    fn complete_puzzle1(&mut self, services: &mut Services) {
        info!("Karnaugh Puzzle 1 solved! Activating Wi-Fi and HTTP server.");

        self.activate_network(services);

        self.karnaugh_stage = KarnaughStage::Puzzle2;
        self.current_pattern = 0;
        self.pass_checked = 0;
        self.pass_matched = 0;
        self.puzzle2_checked = 0;
        self.puzzle2_matched = 0;
        self.paused = false;
        self.drive_current_pattern(services);
        self.karnaugh_timer.reset();
        info!("GameState: started {}", self.karnaugh_stage.label());
    }

    fn complete_puzzle2(&mut self, services: &mut Services) {
        info!("Karnaugh Puzzle 2 solved! Opening front OLED latch (servo 2) and starting OLED.");

        self.open_front_latch(services);
        self.enable_oled_code();
        self.karnaugh_stage = KarnaughStage::Done;
        self.pass_checked = 0;
        self.pass_matched = 0;
        self.puzzle2_checked = 0;
        self.puzzle2_matched = 0;
        self.paused = false;
        self.turn_off_karnaugh_leds(services);
    }

    fn open_front_latch(&mut self, services: &mut Services) {
        if self.front_latch_opened {
            return;
        }
        if let Err(err) = services.servo.set_angle(ServoId::Second, SERVO2_OPEN_DEG) {
            warn!("GameState: failed to open front latch (servo 2): {err:?}");
        } else {
            self.front_latch_opened = true;
            info!("GameState: front latch (servo 2) opened ({SERVO2_OPEN_DEG} deg)");
        }
    }

    fn open_main_latch(&mut self, services: &mut Services) {
        if self.box_opened {
            return;
        }
        if let Err(err) = services.servo.set_angle(ServoId::First, SERVO1_OPEN_DEG) {
            warn!("GameState: failed to open main box latch (servo 1): {err:?}");
        } else {
            self.box_opened = true;
            info!("GameState: main box latch (servo 1) opened ({SERVO1_OPEN_DEG} deg)");
        }
    }

    fn step_rfid_override(&mut self, services: &mut Services) {
        if self.box_opened {
            info!("RFID stepper (step 4): resetting servos, OLED, and Karnaugh puzzles");
            self.reset_game(services);
            return;
        }

        match self.karnaugh_stage {
            KarnaughStage::Puzzle1 => {
                info!("RFID stepper (step 1): marking Puzzle 1 solved");
                self.complete_puzzle1(services);
            }
            KarnaughStage::Puzzle2 => {
                info!("RFID stepper (step 2): marking Puzzle 2 solved");
                self.complete_puzzle2(services);
            }
            KarnaughStage::Done => {
                info!("RFID stepper (step 3): opening main box servo as well");
                self.open_box_fully(services);
            }
        }
    }

    fn reset_game(&mut self, services: &mut Services) {
        if let Err(err) = services
            .servo
            .set_both_angles(SERVO1_CLOSED_DEG, SERVO2_CLOSED_DEG)
        {
            warn!("GameState: failed to close servos on reset: {err:?}");
        } else {
            info!(
                "GameState: servos closed (servo1={SERVO1_CLOSED_DEG} deg, servo2={SERVO2_CLOSED_DEG} deg)"
            );
        }

        self.front_latch_opened = false;
        self.box_opened = false;
        self.next_message_idx = 0;

        if self.oled_initialized {
            services.oled.clear();
            if let Err(err) = services.oled.flush() {
                warn!("GameState: failed to clear OLED on reset: {err:?}");
            }
        }
        self.oled_enabled = false;
        self.oled_dirty = false;
        self.oled_mode = OledMode::EncryptionCode;

        let _ = services.ws_client.take_open_requested();

        self.karnaugh_stage = KarnaughStage::Puzzle1;
        self.current_pattern = 0;
        self.pass_checked = 0;
        self.pass_matched = 0;
        self.puzzle2_checked = 0;
        self.puzzle2_matched = 0;
        self.paused = false;
        self.drive_current_pattern(services);
        self.karnaugh_timer.reset();
        info!("GameState: reset complete; back to {}", self.karnaugh_stage.label());
    }

    fn open_box_fully(&mut self, services: &mut Services) {
        self.open_main_latch(services);
        self.open_front_latch(services);
        self.karnaugh_stage = KarnaughStage::Done;
        self.paused = false;
        self.turn_off_karnaugh_leds(services);
        self.enable_oled_code();
    }

    fn enable_oled_code(&mut self) {
        if !self.oled_enabled {
            self.oled_enabled = true;
            self.oled_mode = OledMode::EncryptionCode;
            self.oled_dirty = true;
        }
    }

    fn poll_websocket(&mut self, services: &mut Services) {
        if services.wifi.is_connected() && (!self.ws_retry_started || self.ws_retry_timer.poll()) {
            self.ws_retry_started = true;
            if let Err(err) = services.ws_client.ensure_connected() {
                warn!("GameState: WebSocket connect failed: {err:?}");
            }
        }

        if services.ws_client.take_open_requested() && !self.box_opened {
            info!("Box opened via WebSocket");
            self.open_main_latch(services);
            self.enable_oled_code();
        }
    }

    fn poll_rfid(&mut self, services: &mut Services) {
        if self.rfid_started && !self.rfid_timer.poll() {
            return;
        }
        self.rfid_started = true;

        if !services.rfid.is_ready() {
            return;
        }

        let card = match services.rfid.poll_card() {
            Ok(Some(card)) => card,
            Ok(None) => {
                self.rfid_last_uid = None;
                return;
            }
            Err(err) => {
                warn!("GameState: RFID poll failed: {err:?}");
                return;
            }
        };

        if self.rfid_last_uid.as_deref() == Some(card.uid.as_slice()) {
            return;
        }

        let uid_hex = card.uid_hex();
        self.rfid_last_uid = Some(card.uid);
        info!("GameState: RFID card tapped UID = {uid_hex}");

        if uid_matches(&uid_hex, KARNAUGH_SKIP_RFID_UID) {
            self.step_rfid_override(services);
            return;
        }

        if !self.box_opened {
            if uid_matches(&uid_hex, BACKUP_RFID_UID) {
                info!("Backup RFID card recognized! Opening box immediately.");
                self.open_box_fully(services);
            } else {
                info!("Ignoring unrecognized RFID card while box is closed.");
            }
            return;
        }

        if !RFID_MESSAGES.is_empty() {
            let idx = self.next_message_idx;
            self.next_message_idx = (self.next_message_idx + 1) % RFID_MESSAGES.len();
            self.oled_enabled = true;
            self.oled_mode = OledMode::Message(idx);
            self.oled_dirty = true;
            info!(
                "GameState: displaying RFID message {idx}: {}",
                RFID_MESSAGES[idx]
            );
        }
    }

    fn update_oled(&mut self, services: &mut Services) {
        if !self.oled_enabled {
            return;
        }

        if !self.oled_initialized {
            if self.oled_init_attempted && !self.oled_retry_timer.poll() {
                return;
            }
            self.oled_init_attempted = true;

            match services.oled.init().and_then(|()| {
                services.oled.clear();
                services.oled.flush()
            }) {
                Ok(()) => {
                    info!("SH1106 OLED display initialized");
                    self.oled_initialized = true;
                    self.oled_dirty = true;
                }
                Err(err) => {
                    warn!("GameState: OLED init failed: {err:?}");
                    return;
                }
            }
        }

        if !self.oled_dirty {
            return;
        }

        match self.oled_mode {
            OledMode::EncryptionCode => {
                draw_encryption_code(&mut services.oled, ENCRYPTION_KEY_CODE);
            }
            OledMode::Message(idx) => {
                if let Some(msg) = RFID_MESSAGES.get(idx) {
                    draw_wrapped_message(&mut services.oled, msg);
                }
            }
        }

        match services.oled.flush() {
            Ok(()) => {
                self.oled_dirty = false;
            }
            Err(err) => {
                warn!("GameState: OLED flush failed: {err:?}");
            }
        }
    }
}

impl StateTypeTrait for GameState {
    fn run(&mut self, state_manager: &mut StateManager) {
        let services = &mut state_manager.resources.services;

        self.ensure_initialized(services);
        self.process_commands(services);

        if self.karnaugh_stage != KarnaughStage::Done && !self.paused && self.karnaugh_timer.poll()
        {
            self.step_karnaugh(services, false);
        }

        self.poll_websocket(services);
        self.poll_rfid(services);
        self.update_oled(services);
    }
}

fn normalize_uid(uid: &str) -> String {
    uid.chars()
        .filter(|c| !matches!(c, ':' | '-' | ' ' | '\t'))
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn uid_matches(uid_hex: &str, configured_uid: &str) -> bool {
    let expected = normalize_uid(configured_uid);
    !expected.is_empty() && normalize_uid(uid_hex) == expected
}

fn print_help() {
    info!("GameState console ready. Commands:");
    info!("  next | solve  -> mark current Karnaugh puzzle solved");
    info!("  status        -> print current stage, Wi-Fi, HTTP, WS, latch, and OLED status");
    info!("  pause         -> freeze automatic Karnaugh LED sweep");
    info!("  resume        -> resume automatic Karnaugh LED sweep");
    info!("  step          -> advance 1 Karnaugh pattern while paused");
    info!(
        "  speed <ms>    -> set Karnaugh sweep interval ({MIN_KARNAUGH_STEP_MS}..={MAX_KARNAUGH_STEP_MS} ms)"
    );
    info!("  open          -> force-open both latches and start OLED");
    info!("  help | ?      -> show this help");
}

fn parse_command(line: &str) -> Option<GameCommand> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    match parts.as_slice() {
        [] => None,
        ["help"] | ["?"] => {
            print_help();
            None
        }
        [cmd] => match cmd.to_ascii_lowercase().as_str() {
            "next" | "solve" => Some(GameCommand::Next),
            "status" => Some(GameCommand::Status),
            "pause" => Some(GameCommand::Pause),
            "resume" => Some(GameCommand::Resume),
            "step" => Some(GameCommand::Step),
            "open" => Some(GameCommand::Open),
            _ => {
                warn!("Unknown command '{line}'. Type 'help' for available commands.");
                None
            }
        },
        [cmd, arg] if cmd.eq_ignore_ascii_case("speed") => match arg.parse::<u64>() {
            Ok(ms) => Some(GameCommand::Speed(ms)),
            Err(_) => {
                warn!("Invalid speed '{arg}'. Example: `speed 500`.");
                None
            }
        },
        _ => {
            warn!("Unrecognized command '{line}'. Type 'help' for available commands.");
            None
        }
    }
}
