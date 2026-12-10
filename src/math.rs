// SPDX-License-Identifier: GPL-3.0

//! The speed of the cat and the smoothing of its changes: `math.js` of RunCat for GNOME Shell, in Rust.

/// How slowly the speed follows the target, in milliseconds (the time constant of the smoothing).
pub const ANIMATION_SMOOTHING_TAU_MS: f64 = 500.0;

/// A step longer than this (or than one frame) is a stall of the program, not time the cat ran.
pub const MAX_FRAME_DELTA_MS: f64 = 250.0;

/// The length of one cycle of the frames, in milliseconds, for a CPU utilization in [0, 1]:
/// 1100 ms when the CPU is idle, 250 ms when it is fully used.
#[must_use]
pub fn animation_cycle_duration_ms(cpu_utilization: f64) -> f64 {
    (250.0 + 850.0 * (1.0 - cpu_utilization).powi(2)).ceil()
}

/// The frame to show and how long to wait for the next one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tick {
    pub index: usize,
    /// In milliseconds. Not finite when there are no frames: the caller does not animate then.
    pub next_delay_ms: f64,
}

/// `createAnimationTicker`: keeps the phase of the cycle, so that a change of speed does not make the cat jump.
#[derive(Debug, Clone)]
pub struct AnimationTicker {
    tau_ms: f64,
    target_duration_ms: f64,
    smoothed_duration_ms: f64,
    phase: f64,
    last_tick_ms: f64,
}

impl Default for AnimationTicker {
    fn default() -> Self {
        Self::new(ANIMATION_SMOOTHING_TAU_MS)
    }
}

impl AnimationTicker {
    #[must_use]
    pub fn new(tau_ms: f64) -> Self {
        Self {
            tau_ms,
            target_duration_ms: 0.0,
            smoothed_duration_ms: 0.0,
            phase: 0.0,
            last_tick_ms: f64::NAN,
        }
    }

    /// `setTargetDuration`: with `immediate` (or the first time) the speed changes at once, otherwise it is
    /// approached by `advance_to`.
    pub fn set_target_duration(&mut self, duration_ms: f64, immediate: bool) {
        if !duration_ms.is_finite() || duration_ms <= 0.0 {
            return;
        }
        self.target_duration_ms = duration_ms;
        if immediate || self.smoothed_duration_ms <= 0.0 {
            self.smoothed_duration_ms = duration_ms;
        }
    }

    /// `advanceTo`: `now_ms` is a monotonic time in milliseconds.
    pub fn advance_to(&mut self, now_ms: f64, frames_count: u32) -> Tick {
        let frames = f64::from(frames_count);
        let dt = now_ms - self.last_tick_ms;
        self.last_tick_ms = now_ms;

        let stall_threshold_ms = MAX_FRAME_DELTA_MS.max(self.smoothed_duration_ms / frames);

        if dt.is_finite() && dt > 0.0 && dt <= stall_threshold_ms && self.smoothed_duration_ms > 0.0
        {
            let alpha = 1.0 - (-dt / self.tau_ms).exp();
            self.smoothed_duration_ms +=
                alpha * (self.target_duration_ms - self.smoothed_duration_ms);
            self.phase = (self.phase + dt / self.smoothed_duration_ms) % 1.0;
        }

        let index = sprite_index(self.phase, frames_count);
        let next_frame_phase = ((self.phase * frames).floor() + 1.0) / frames;

        let next_delay_ms = if self.smoothed_duration_ms > 0.0 {
            ((next_frame_phase - self.phase) * self.smoothed_duration_ms)
                .ceil()
                .max(1.0)
        } else {
            MAX_FRAME_DELTA_MS
        };

        Tick {
            index,
            next_delay_ms,
        }
    }
}

/// `getSpriteIndex`: the frame at this phase of the cycle, `floor(phase * frames_count)`. It is counted (how many of
/// the boundaries `1/n, 2/n, ...` the phase has passed) so that no float has to be turned into an integer.
fn sprite_index(phase: f64, frames_count: u32) -> usize {
    let position = phase * f64::from(frames_count);
    (1..frames_count)
        .take_while(|&boundary| f64::from(boundary) <= position)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cycle_is_1100_ms_when_idle_and_250_ms_when_busy() {
        assert_eq!(animation_cycle_duration_ms(0.0), 1100.0);
        assert_eq!(animation_cycle_duration_ms(1.0), 250.0);
        // 250 + 850 * 0.25 = 462.5, rounded up
        assert_eq!(animation_cycle_duration_ms(0.5), 463.0);
    }

    #[test]
    fn the_first_tick_shows_the_first_frame_and_waits_for_a_fifth_of_the_cycle() {
        let mut ticker = AnimationTicker::default();
        ticker.set_target_duration(1100.0, true);
        let tick = ticker.advance_to(1000.0, 5);
        assert_eq!(
            tick,
            Tick {
                index: 0,
                next_delay_ms: 220.0
            }
        );
    }

    #[test]
    fn the_frames_follow_one_another_at_a_steady_speed() {
        let mut ticker = AnimationTicker::default();
        ticker.set_target_duration(1100.0, true);
        let mut now = 0.0;
        let mut seen = Vec::new();
        let mut tick = ticker.advance_to(now, 5);
        for _ in 0..5 {
            seen.push(tick.index);
            now += tick.next_delay_ms;
            tick = ticker.advance_to(now, 5);
        }
        assert_eq!(seen, [0, 1, 2, 3, 4]);
        // one whole cycle later it is at the first frame again
        assert_eq!(tick.index, 0);
    }

    #[test]
    fn a_stall_is_not_counted_as_running_time() {
        let mut ticker = AnimationTicker::default();
        ticker.set_target_duration(1100.0, true);
        ticker.advance_to(0.0, 5);
        // 10 s later (the machine was suspended): the cat has not moved
        let tick = ticker.advance_to(10_000.0, 5);
        assert_eq!(tick.index, 0);
    }

    #[test]
    fn a_change_of_speed_is_approached_not_jumped_to() {
        let mut ticker = AnimationTicker::default();
        ticker.set_target_duration(1100.0, true);
        ticker.advance_to(0.0, 5);
        ticker.set_target_duration(250.0, false);
        let before = ticker.smoothed_duration_ms;
        ticker.advance_to(200.0, 5);
        assert!(ticker.smoothed_duration_ms < before);
        assert!(ticker.smoothed_duration_ms > 250.0);
        // immediately: at once
        ticker.set_target_duration(250.0, true);
        assert_eq!(ticker.smoothed_duration_ms, 250.0);
    }

    #[test]
    fn a_target_that_is_not_a_duration_is_ignored() {
        let mut ticker = AnimationTicker::default();
        ticker.set_target_duration(f64::NAN, true);
        ticker.set_target_duration(0.0, true);
        ticker.set_target_duration(-5.0, true);
        assert_eq!(ticker.smoothed_duration_ms, 0.0);
        // without a duration the next tick falls back to the longest step
        assert_eq!(ticker.advance_to(0.0, 5).next_delay_ms, MAX_FRAME_DELTA_MS);
    }

    #[test]
    fn without_frames_the_index_is_zero() {
        let mut ticker = AnimationTicker::default();
        ticker.set_target_duration(1100.0, true);
        assert_eq!(ticker.advance_to(0.0, 0).index, 0);
    }
}
