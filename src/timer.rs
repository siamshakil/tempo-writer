//! Writing timer. All methods take `now` so the logic can be tested without waiting.

use std::time::{Duration, Instant};

const POMODORO: Duration = Duration::from_secs(25 * 60);
/// Ten hours.
pub const MAX_TARGET: u64 = 10 * 3600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    CountUp,
    CountDown,
}

#[derive(Debug)]
pub struct Timer {
    mode: Mode,
    target: Duration,
    /// Where counting up ends, if anywhere.
    limit: Option<Duration>,
    /// Time collected before the current run.
    accumulated: Duration,
    /// Set while the timer is running.
    started: Option<Instant>,
    finished: bool,
    /// Set during a pomodoro: the mode and target to go back to.
    before_pomodoro: Option<(Mode, Duration)>,
}

impl Default for Timer {
    fn default() -> Self {
        Self {
            mode: Mode::CountUp,
            target: Duration::from_secs(40 * 60),
            limit: None,
            accumulated: Duration::ZERO,
            started: None,
            finished: false,
            before_pomodoro: None,
        }
    }
}

impl Timer {
    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn target_seconds(&self) -> u64 {
        self.target.as_secs()
    }

    /// Where counting up ends, or 0 if it goes on until stopped.
    pub fn limit_seconds(&self) -> u64 {
        self.limit.map_or(0, |limit| limit.as_secs())
    }

    pub fn is_pomodoro(&self) -> bool {
        self.before_pomodoro.is_some()
    }

    /// Starts a 25-minute countdown. The next reset brings back the usual settings.
    pub fn start_pomodoro(&mut self, now: Instant) {
        self.reset();
        self.before_pomodoro = Some((self.mode, self.target));
        self.mode = Mode::CountDown;
        self.target = POMODORO;
        self.started = Some(now);
    }

    pub fn is_running(&self) -> bool {
        self.started.is_some()
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Stopped with time on the clock.
    pub fn is_paused(&self) -> bool {
        !self.is_running() && !self.finished && self.accumulated > Duration::ZERO
    }

    /// Changing the mode resets the timer.
    pub fn set_mode(&mut self, mode: Mode) {
        if self.mode != mode {
            self.reset();
            self.mode = mode;
        }
    }

    /// Changing the countdown length resets the timer.
    pub fn set_target_seconds(&mut self, seconds: u64) {
        let mode = self.mode;
        self.reset();
        self.mode = mode;
        self.target = Duration::from_secs(seconds.clamp(1, MAX_TARGET));
    }

    /// Changing the end of counting up resets the timer. 0 is no end.
    pub fn set_limit_seconds(&mut self, seconds: u64) {
        self.reset();
        self.limit = (seconds > 0).then(|| Duration::from_secs(seconds.min(MAX_TARGET)));
    }

    /// Running time at which the timer ends by itself.
    fn end(&self) -> Option<Duration> {
        match self.mode {
            Mode::CountUp => self.limit,
            Mode::CountDown => Some(self.target),
        }
    }

    pub fn toggle(&mut self, now: Instant) {
        if self.is_running() {
            self.accumulated = self.elapsed(now);
            self.started = None;
        } else {
            if self.finished {
                self.reset();
            }
            self.started = Some(now);
        }
    }

    pub fn reset(&mut self) {
        self.accumulated = Duration::ZERO;
        self.started = None;
        self.finished = false;
        if let Some((mode, target)) = self.before_pomodoro.take() {
            self.mode = mode;
            self.target = target;
        }
    }

    /// Returns true once, at the moment a countdown reaches zero or counting up its end.
    pub fn tick(&mut self, now: Instant) -> bool {
        if let Some(end) = self.end()
            && self.is_running()
            && self.elapsed(now) >= end
        {
            self.accumulated = end;
            self.started = None;
            self.finished = true;
            return true;
        }
        false
    }

    /// Running time so far, without pauses.
    pub fn elapsed(&self, now: Instant) -> Duration {
        self.accumulated
            + self
                .started
                .map_or(Duration::ZERO, |s| now.saturating_duration_since(s))
    }

    /// The time to show, as `HH:MM:SS`.
    pub fn display(&self, now: Instant) -> String {
        let secs = match self.mode {
            Mode::CountUp => self.elapsed(now).as_secs(),
            // Round up, so a countdown shows 00:00:00 only when it is really over.
            Mode::CountDown => self
                .target
                .saturating_sub(self.elapsed(now))
                .as_millis()
                .div_ceil(1000) as u64,
        };
        format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    }
}

/// Time since the last log, such as `+30s` or `+1m 30s`.
pub fn format_gap(seconds: u64) -> String {
    let parts = [
        (seconds / 3600, 'h'),
        (seconds / 60 % 60, 'm'),
        (seconds % 60, 's'),
    ];
    let parts: Vec<_> = parts
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, unit)| format!("{n}{unit}"))
        .collect();
    format!("+{}", parts.join(" "))
}

/// Reads a length such as `27s`, `5m`, `1h 30m`, `1:30` or `40`, in seconds. A number on its
/// own is in minutes.
pub fn parse_length(text: &str) -> Option<u64> {
    let text = text.trim().to_lowercase();
    let seconds = if text.contains(':') {
        let parts: Vec<u64> = text
            .split(':')
            .map(|part| part.trim().parse().ok())
            .collect::<Option<_>>()?;
        match parts[..] {
            [m, s] => (m * 60 + s) as f64,
            [h, m, s] => (h * 3600 + m * 60 + s) as f64,
            _ => return None,
        }
    } else {
        let mut total = 0.0;
        // What a number without a unit means: `1h 30` is 30 minutes, `1m 30` is 30 seconds.
        let mut default_unit = 60.0;
        let mut rest = text.as_str();
        while !rest.is_empty() {
            let end = rest
                .find(|c: char| !c.is_ascii_digit() && c != '.')
                .unwrap_or(rest.len());
            let number: f64 = rest[..end].parse().ok()?;
            rest = rest[end..].trim_start();
            let end = rest
                .find(|c: char| !c.is_alphabetic())
                .unwrap_or(rest.len());
            let unit = match &rest[..end] {
                "" => default_unit,
                "h" | "hr" | "hour" | "hours" => 3600.0,
                "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
                "s" | "sec" | "secs" | "second" | "seconds" => 1.0,
                _ => return None,
            };
            total += number * unit;
            default_unit = if unit == 3600.0 { 60.0 } else { 1.0 };
            rest = rest[end..].trim_start();
        }
        total
    };
    (seconds >= 1.0).then(|| (seconds.round() as u64).min(MAX_TARGET))
}

/// The opposite of [`parse_length`]: `40 min`, `27 s` or `1 min 30 s`.
pub fn format_length(seconds: u64) -> String {
    match (seconds / 60, seconds % 60) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m} min {s} s"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(start: Instant, secs: u64) -> Instant {
        start + Duration::from_secs(secs)
    }

    #[test]
    fn counts_up_and_excludes_paused_time() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        t.toggle(t0);
        assert_eq!(t.display(after(t0, 65)), "00:01:05");
        t.toggle(after(t0, 65));
        assert!(t.is_paused());
        assert_eq!(t.display(after(t0, 500)), "00:01:05");
        t.toggle(after(t0, 500));
        assert_eq!(t.display(after(t0, 510)), "00:01:15");
    }

    #[test]
    fn reset_stops_and_clears() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        t.toggle(t0);
        t.reset();
        assert!(!t.is_running());
        assert_eq!(t.display(after(t0, 10)), "00:00:00");
    }

    #[test]
    fn countdown_finishes_once_then_restarts() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        t.set_mode(Mode::CountDown);
        t.set_target_seconds(60);
        assert_eq!(t.display(t0), "00:01:00");
        t.toggle(t0);
        assert!(!t.tick(after(t0, 59)));
        assert_eq!(t.display(after(t0, 59)), "00:00:01");
        assert!(t.tick(after(t0, 61)));
        assert!(!t.tick(after(t0, 62)));
        assert!(t.is_finished());
        assert_eq!(t.display(after(t0, 62)), "00:00:00");
        t.toggle(after(t0, 70));
        assert_eq!(t.display(after(t0, 70)), "00:01:00");
    }

    #[test]
    fn counting_up_ends_only_if_a_time_is_set() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        t.toggle(t0);
        assert!(!t.tick(after(t0, 9 * 3600)));
        t.set_limit_seconds(60);
        assert!(!t.is_running());
        t.toggle(t0);
        assert!(!t.tick(after(t0, 59)));
        assert_eq!(t.display(after(t0, 59)), "00:00:59");
        assert!(t.tick(after(t0, 61)));
        assert!(!t.tick(after(t0, 62)));
        assert!(t.is_finished());
        // Not a second more, also when logged later.
        assert_eq!(t.display(after(t0, 90)), "00:01:00");
        t.toggle(after(t0, 100));
        assert_eq!(t.display(after(t0, 100)), "00:00:00");
        // A pomodoro in between doesn't change it.
        t.start_pomodoro(t0);
        assert!(!t.tick(after(t0, 61)));
        t.reset();
        assert_eq!((t.mode(), t.limit_seconds()), (Mode::CountUp, 60));
        t.set_limit_seconds(0);
        t.toggle(t0);
        assert!(!t.tick(after(t0, 61)));
    }

    #[test]
    fn shows_gaps_without_empty_parts() {
        for (seconds, text) in [
            (30, "+30s"),
            (60, "+1m"),
            (90, "+1m 30s"),
            (3605, "+1h 5s"),
            (7384, "+2h 3m 4s"),
        ] {
            assert_eq!(format_gap(seconds), text);
        }
    }

    #[test]
    fn reads_lengths() {
        for (text, seconds) in [
            ("27s", 27),
            ("27 sec", 27),
            ("40", 40 * 60),
            ("5m", 300),
            ("1.5", 90),
            ("1m30s", 90),
            ("1m 30", 90),
            ("1:30", 90),
            ("1h 30", 5400),
            ("1:00:05", 3605),
            ("99h", MAX_TARGET),
        ] {
            assert_eq!(parse_length(text), Some(seconds), "{text}");
        }
        for text in ["", "s", "0", "0s", "abc", "5x", "1:2:3:4", "-5", "1:"] {
            assert_eq!(parse_length(text), None, "{text}");
        }
        for seconds in [1, 27, 60, 90, 2400, MAX_TARGET] {
            assert_eq!(parse_length(&format_length(seconds)), Some(seconds));
        }
    }

    #[test]
    fn pomodoro_leaves_the_usual_settings_alone() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        t.start_pomodoro(t0);
        assert_eq!(t.display(t0), "00:25:00");
        assert!(!t.tick(after(t0, 25 * 60 - 1)));
        assert!(t.tick(after(t0, 25 * 60)));
        assert!(t.is_pomodoro() && t.is_finished());
        // Another one, stopped early.
        t.start_pomodoro(t0);
        t.reset();
        assert!(!t.is_pomodoro());
        assert_eq!((t.mode(), t.target_seconds()), (Mode::CountUp, 40 * 60));
    }

    #[test]
    fn shows_hours() {
        let t0 = Instant::now();
        let mut t = Timer::default();
        t.toggle(t0);
        assert_eq!(t.display(after(t0, 3 * 3600 + 2 * 60 + 1)), "03:02:01");
    }
}
