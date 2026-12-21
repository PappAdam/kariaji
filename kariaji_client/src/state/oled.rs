use std::time::Duration;

use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_5X8},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Baseline, Text},
};
use log::{info, warn};

use crate::{
    services::OledDisplay,
    state::{StateManager, StateTypeTrait},
    utils::Timer,
};

const REFRESH_INTERVAL: Duration = Duration::from_millis(500);
const RETRY_INTERVAL: Duration = Duration::from_secs(2);
const LINE_HEIGHT: i32 = 8;

#[derive(Debug)]
pub struct OledState {
    refresh_timer: Timer,
    retry_timer: Timer,
    ticks: u32,
    initialized: bool,
}

impl Default for OledState {
    fn default() -> Self {
        Self::new()
    }
}

impl OledState {
    pub fn new() -> Self {
        Self {
            refresh_timer: Timer::new(REFRESH_INTERVAL),
            retry_timer: Timer::new(RETRY_INTERVAL),
            ticks: 0,
            initialized: false,
        }
    }
}

fn draw_line(
    display: &mut OledDisplay,
    row: i32,
    text: &str,
    style: MonoTextStyle<'_, BinaryColor>,
) {
    let _ = Text::with_baseline(text, Point::new(0, row * LINE_HEIGHT), style, Baseline::Top)
        .draw(display);
}

impl StateTypeTrait for OledState {
    fn run(&mut self, state_manager: &mut StateManager) {
        let services = &mut state_manager.resources.services;

        if !self.initialized {
            if self.ticks > 0 && !self.retry_timer.poll() {
                return;
            }
            self.ticks = self.ticks.wrapping_add(1);

            match services.oled.init().and_then(|()| {
                services.oled.clear();
                services.oled.flush()
            }) {
                Ok(()) => {
                    info!("SH1106 OLED display initialized at 0x3C");
                    self.initialized = true;
                    self.refresh_timer.reset();
                }
                Err(err) => {
                    warn!("OLED init failed (check SDA=GPIO21, SCL=GPIO22, VCC=3.3V): {err:?}");
                    return;
                }
            }
        } else if !self.refresh_timer.poll() {
            return;
        }

        let wifi_connected = services.wifi.is_connected();
        let wifi_status = if wifi_connected {
            "WiFi: Connected"
        } else if services.wifi.is_started() {
            "WiFi: AP / Ready"
        } else {
            "WiFi: Offline"
        };

        let tick_line = format!("Tick: {}", self.ticks);
        let style = MonoTextStyle::new(&FONT_5X8, BinaryColor::On);

        services.oled.clear();
        draw_line(&mut services.oled, 0, "KARIAJI 1.3 OLED", style);
        draw_line(&mut services.oled, 2, "SDA:21  SCL:22", style);
        draw_line(&mut services.oled, 3, "I2C:0x3C  SH1106", style);
        draw_line(&mut services.oled, 5, wifi_status, style);
        if wifi_connected {
            if let Some(ip) = services.wifi.sta_ip() {
                draw_line(&mut services.oled, 6, &format!("IP: {ip}"), style);
            }
        }
        draw_line(&mut services.oled, 7, &tick_line, style);

        if let Err(err) = services.oled.flush() {
            warn!("OLED flush failed: {err:?}");
        }

        self.ticks = self.ticks.wrapping_add(1);
    }
}
