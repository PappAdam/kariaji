use std::io::{self, Write};
use std::ptr;
use std::time::{Duration, Instant};

use esp_idf_svc::sys::{
    TickType_t, uart_driver_install, uart_is_driver_installed, uart_port_t_UART_NUM_0,
    uart_read_bytes,
};
use log::warn;

const UART_RX_BUF_SIZE: i32 = 256;
const UART_READER_STACK_SIZE: usize = 4096;

#[derive(Debug, Clone, Copy)]
pub struct Timer {
    started_at: Option<Instant>,
    duration: Duration,
}

impl Timer {
    pub fn new(duration: Duration) -> Self {
        Self {
            started_at: None,
            duration,
        }
    }

    pub fn is_expired(&mut self) -> bool {
        let start = *self.started_at.get_or_insert_with(Instant::now);
        start.elapsed() >= self.duration
    }

    pub fn poll(&mut self) -> bool {
        if self.is_expired() {
            self.started_at = Some(Instant::now());
            return true;
        }
        false
    }

    pub fn reset(&mut self) {
        self.started_at = None;
    }

    pub fn set_duration(&mut self, duration: Duration) {
        self.duration = duration;
        self.started_at = None;
    }

    pub fn duration(&self) -> Duration {
        self.duration
    }
}

/// Spawns a background thread reading lines from UART0 and passing each trimmed non-empty line to `on_line`.
/// Returning `false` from `on_line` stops the reader loop.
pub fn spawn_uart_line_reader<F>(thread_name: &str, on_line: F)
where
    F: FnMut(&str) -> bool + Send + 'static,
{
    if let Err(err) = std::thread::Builder::new()
        .name(thread_name.into())
        .stack_size(UART_READER_STACK_SIZE)
        .spawn(move || uart_reader_loop(on_line))
    {
        warn!("{thread_name}: failed to spawn serial input thread: {err:?}");
    }
}

fn uart_reader_loop<F>(mut on_line: F)
where
    F: FnMut(&str) -> bool,
{
    unsafe {
        if !uart_is_driver_installed(uart_port_t_UART_NUM_0) {
            let err = uart_driver_install(
                uart_port_t_UART_NUM_0,
                UART_RX_BUF_SIZE,
                0,
                0,
                ptr::null_mut(),
                0,
            );
            if err != 0 {
                warn!("uart_driver_install failed with {err}");
                return;
            }
        }
    }

    let mut line = String::new();
    let mut byte = [0u8; 1];

    loop {
        let read = unsafe {
            uart_read_bytes(
                uart_port_t_UART_NUM_0,
                byte.as_mut_ptr().cast(),
                1,
                TickType_t::MAX,
            )
        };
        if read <= 0 {
            continue;
        }

        match byte[0] {
            b'\r' | b'\n' => {
                if line.is_empty() {
                    continue;
                }
                println!();
                let trimmed = line.trim().to_owned();
                line.clear();
                if !trimmed.is_empty() && !on_line(&trimmed) {
                    break;
                }
            }
            0x08 | 0x7f => {
                if line.pop().is_some() {
                    print!("\x08 \x08");
                    let _ = io::stdout().flush();
                }
            }
            b if b.is_ascii_graphic() || b == b' ' => {
                line.push(b as char);
                print!("{}", b as char);
                let _ = io::stdout().flush();
            }
            _ => {}
        }
    }
}
