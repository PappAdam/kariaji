use std::time::{Duration, Instant};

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
}
