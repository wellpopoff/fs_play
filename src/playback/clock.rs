use std::time::Instant;

/// Wall-clock based playback clock. Audio playback will replace the time
/// source in M2, but the interface stays the same.
pub struct Clock {
    base_ms: f64,
    started: Instant,
    running: bool,
    rate: f64,
}

impl Clock {
    pub fn new() -> Self {
        Self {
            base_ms: 0.0,
            started: Instant::now(),
            running: false,
            rate: 1.0,
        }
    }

    pub fn position_ms(&self) -> f64 {
        if self.running {
            self.base_ms + self.started.elapsed().as_secs_f64() * 1000.0 * self.rate
        } else {
            self.base_ms
        }
    }

    pub fn set_running(&mut self, running: bool) {
        if running == self.running {
            return;
        }
        let now = self.position_ms();
        self.base_ms = now;
        self.started = Instant::now();
        self.running = running;
    }

    #[allow(dead_code)]
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Move the clock to an absolute position without changing run state.
    pub fn set_position(&mut self, position_ms: f64) {
        self.base_ms = position_ms.max(0.0);
        self.started = Instant::now();
    }

    #[allow(dead_code)]
    pub fn rate(&self) -> f64 {
        self.rate
    }

    #[allow(dead_code)]
    pub fn set_rate(&mut self, rate: f64) {
        let now = self.position_ms();
        self.base_ms = now;
        self.started = Instant::now();
        self.rate = rate.clamp(0.1, 8.0);
    }
}

impl Default for Clock {
    fn default() -> Self {
        Self::new()
    }
}
