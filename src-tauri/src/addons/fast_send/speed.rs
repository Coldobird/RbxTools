//! A download's speed: an exponential moving average over about half a
//! minute. Downloads count whole 4 MiB chunks, which finish in bursts, so a
//! short window would jump between 0 and a few MB/s.

use std::time::{Duration, Instant};

/// How far back the average mostly looks.
const TIME_CONSTANT: Duration = Duration::from_secs(30);

pub struct Speed {
    started: Instant,
    last: (Instant, u64),
    average: f64,
}

impl Speed {
    /// Starts measuring at `now`, with `done` bytes already downloaded.
    pub fn new(now: Instant, done: u64) -> Self {
        Self { started: now, last: (now, done), average: 0.0 }
    }

    /// Takes the bytes done by `now` and returns bytes per second.
    pub fn sample(&mut self, now: Instant, done: u64) -> f64 {
        let (then, before) = self.last;
        let seconds = now.duration_since(then).as_secs_f64();
        if seconds > 0.0 {
            let rate = done.saturating_sub(before) as f64 / seconds;
            self.average += fade(seconds) * (rate - self.average);
            self.last = (now, done);
        }
        // The average starts at 0, so early on it's scaled up to the plain
        // average so far instead of reading low for half a minute.
        let warmed = fade(now.duration_since(self.started).as_secs_f64());
        if warmed > 0.0 {
            self.average / warmed
        } else {
            0.0
        }
    }
}

/// How much of the average `seconds` of new samples replace.
fn fade(seconds: f64) -> f64 {
    1.0 - (-seconds / TIME_CONSTANT.as_secs_f64()).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_finishing_in_bursts_read_as_a_steady_speed() {
        // A 4 MiB chunk every 2 seconds is 2 MiB/s; the interface asks twice a second.
        let (chunk, steady) = (4u64 << 20, f64::from(2u32 << 20));
        let start = Instant::now();
        let mut speed = Speed::new(start, 0);
        let mut reading = 0.0;
        for tick in 1..=240u64 {
            reading = speed.sample(start + Duration::from_millis(500 * tick), tick / 4 * chunk);
            if tick >= 4 {
                assert!(reading > steady * 0.5, "{reading} at tick {tick}");
            }
        }
        assert!((reading / steady - 1.0).abs() < 0.05, "{reading}");
    }
}
