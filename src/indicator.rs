// SPDX-License-Identifier: GPL-3.0

//! The state of the cat in the panel: the part of `indicator.js` of RunCat for GNOME Shell that does not draw
//! anything. The extension keeps it in the properties of a GObject and reacts to their `notify::` signals; here
//! the caller says what changed ([`Change`]) and is told what its timer has to do ([`AnimationAction`]).
//! `formatNumber` of `utils.js` is [`Indicator::percentage_text`].

use crate::cpu::MAX_CPU_UTILIZATION;
use crate::math::{AnimationTicker, animation_cycle_duration_ms};
use crate::settings::Settings;
use crate::sprites;

/// `characterState`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterState {
    Active,
    Idle,
}

/// One image: `sprites::frames(state)[index]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub state: CharacterState,
    pub index: usize,
}

/// What changed (the properties that `initAnimation` listens to).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    CpuUsage,
    InvertSpeed,
    IdleThreshold,
    DisplayingItems,
    SmoothSpeedChanges,
}

/// What the timer of the animation has to do (the end of `updateAnimationState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationAction {
    /// `stopAnimation()`, and show this frame (`frames[0]`) or nothing.
    Stop { frame: Option<Frame> },
    /// `showNextFrame()` now: call [`Indicator::show_next_frame`] and arm the timer with what it returns.
    Restart,
    /// The timer that is running goes on.
    Keep,
}

#[derive(Debug, Clone)]
pub struct Indicator {
    pub settings: Settings,
    cpu_usage: f64,
    ticker: AnimationTicker,
    current: Option<Frame>,
}

impl Indicator {
    #[must_use]
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            cpu_usage: 0.0,
            ticker: AnimationTicker::default(),
            current: None,
        }
    }

    /// `cpuUsage`: in [0, 1] (the property of the extension is limited to that range).
    #[must_use]
    pub fn cpu_usage(&self) -> f64 {
        self.cpu_usage
    }

    pub fn set_cpu_usage(&mut self, usage: f64) {
        self.cpu_usage = if usage.is_nan() {
            0.0
        } else {
            usage.clamp(0.0, 1.0)
        };
    }

    /// `characterState`
    #[must_use]
    pub fn character_state(&self) -> CharacterState {
        if self.settings.invert_speed {
            return CharacterState::Active;
        }
        if self.cpu_usage > f64::from(self.settings.idle_threshold) / 100.0 {
            CharacterState::Active
        } else {
            CharacterState::Idle
        }
    }

    /// `frames`
    #[must_use]
    pub fn frames(&self) -> &'static [&'static [u8]] {
        sprites::frames(self.character_state())
    }

    /// The frame on show (`currentSpriteFrame`).
    #[must_use]
    pub fn current_frame(&self) -> Option<Frame> {
        self.current
    }

    /// The utilization the speed follows: the opposite of the CPU's when the speed is inverted.
    fn speed_utilization(&self) -> f64 {
        if self.settings.invert_speed {
            MAX_CPU_UTILIZATION - self.cpu_usage
        } else {
            self.cpu_usage
        }
    }

    fn first_frame(&self) -> Option<Frame> {
        let state = self.character_state();
        (!sprites::frames(state).is_empty()).then_some(Frame { state, index: 0 })
    }

    /// The reaction to a change, as `initAnimation` connects it: the speed changes at once when the smoothing is off
    /// or the speed was inverted.
    pub fn changed(&mut self, change: Change, timer_running: bool) -> AnimationAction {
        let immediate = !self.settings.smooth_speed_changes || change == Change::InvertSpeed;
        self.update_animation_state(immediate, timer_running)
    }

    /// `updateAnimationState`. `timer_running` is whether `animationTimeoutId` is set.
    pub fn update_animation_state(
        &mut self,
        immediate: bool,
        timer_running: bool,
    ) -> AnimationAction {
        self.ticker.set_target_duration(
            animation_cycle_duration_ms(self.speed_utilization()),
            immediate,
        );

        let should_animate = self.settings.displaying_items.character() && self.frames().len() > 1;
        let should_restart = immediate || !timer_running;

        if !should_animate {
            self.current = self.first_frame();
            AnimationAction::Stop {
                frame: self.current,
            }
        } else if should_restart {
            AnimationAction::Restart
        } else {
            AnimationAction::Keep
        }
    }

    /// `showNextFrame`: sets the frame on show and returns the time in milliseconds after which to call it again.
    /// `now_ms` is a monotonic time in milliseconds.
    pub fn show_next_frame(&mut self, now_ms: f64) -> f64 {
        let state = self.character_state();
        let frames_count = u32::try_from(sprites::frames(state).len()).unwrap_or(u32::MAX);
        let tick = self.ticker.advance_to(now_ms, frames_count);
        self.current = Some(Frame {
            state,
            index: tick.index,
        });
        tick.next_delay_ms
    }

    /// `formatNumber(cpuUsage)`: a percentage without decimals, rounded half away from zero as `Intl` does.
    /// (The extension lets `Intl` place the sign by locale; this is the form of the C locale.)
    #[must_use]
    pub fn percentage_text(&self) -> String {
        // `round` first (half away from zero, as `Intl` does), then print the whole number: `{:.0}` alone rounds
        // half to even.
        format!("{:.0}%", (self.cpu_usage * 100.0).round())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::DisplayingItems;

    fn indicator(settings: Settings, usage: f64) -> Indicator {
        let mut indicator = Indicator::new(settings);
        indicator.set_cpu_usage(usage);
        indicator
    }

    #[test]
    fn the_cat_is_idle_until_the_cpu_is_used_above_the_threshold() {
        // threshold 0: any use at all wakes the cat, no use at all lets it sleep
        assert_eq!(
            indicator(Settings::default(), 0.0).character_state(),
            CharacterState::Idle
        );
        assert_eq!(
            indicator(Settings::default(), 0.01).character_state(),
            CharacterState::Active
        );

        let settings = Settings {
            idle_threshold: 20,
            ..Settings::default()
        };
        assert_eq!(
            indicator(settings.clone(), 0.20).character_state(),
            CharacterState::Idle
        );
        assert_eq!(
            indicator(settings, 0.21).character_state(),
            CharacterState::Active
        );
    }

    #[test]
    fn an_inverted_cat_never_sleeps_and_runs_faster_when_the_cpu_is_idle() {
        let settings = Settings {
            invert_speed: true,
            ..Settings::default()
        };
        let idle = indicator(settings.clone(), 0.0);
        assert_eq!(idle.character_state(), CharacterState::Active);
        assert_eq!(idle.speed_utilization(), 1.0);
        assert_eq!(indicator(settings, 1.0).speed_utilization(), 0.0);
    }

    #[test]
    fn the_cpu_usage_is_kept_in_range() {
        let mut indicator = Indicator::new(Settings::default());
        indicator.set_cpu_usage(1.7);
        assert_eq!(indicator.cpu_usage(), 1.0);
        indicator.set_cpu_usage(-0.2);
        assert_eq!(indicator.cpu_usage(), 0.0);
        indicator.set_cpu_usage(f64::NAN);
        assert_eq!(indicator.cpu_usage(), 0.0);
    }

    #[test]
    fn a_sleeping_cat_has_one_frame_and_is_not_animated() {
        let mut indicator = indicator(Settings::default(), 0.0);
        let action = indicator.update_animation_state(false, false);
        assert_eq!(
            action,
            AnimationAction::Stop {
                frame: Some(Frame {
                    state: CharacterState::Idle,
                    index: 0
                })
            }
        );
    }

    #[test]
    fn a_running_cat_starts_its_timer_and_leaves_it_alone_afterwards() {
        let mut indicator = indicator(Settings::default(), 0.5);
        assert_eq!(
            indicator.update_animation_state(false, false),
            AnimationAction::Restart
        );
        assert_eq!(
            indicator.changed(Change::CpuUsage, true),
            AnimationAction::Keep
        );
        // the speed was inverted: at once
        assert_eq!(
            indicator.changed(Change::InvertSpeed, true),
            AnimationAction::Restart
        );
    }

    #[test]
    fn without_the_smoothing_every_change_restarts_the_timer() {
        let settings = Settings {
            smooth_speed_changes: false,
            ..Settings::default()
        };
        let mut indicator = indicator(settings, 0.5);
        assert_eq!(
            indicator.changed(Change::CpuUsage, true),
            AnimationAction::Restart
        );
    }

    #[test]
    fn a_cat_that_is_not_shown_does_not_run() {
        let settings = Settings {
            displaying_items: DisplayingItems::PercentageOnly,
            ..Settings::default()
        };
        let mut indicator = indicator(settings, 0.9);
        assert!(matches!(
            indicator.update_animation_state(false, false),
            AnimationAction::Stop { frame: Some(_) }
        ));
    }

    #[test]
    fn the_frames_are_shown_one_after_another() {
        let mut indicator = indicator(Settings::default(), 0.5);
        indicator.update_animation_state(false, false);
        let mut now = 0.0;
        let mut seen = Vec::new();
        for _ in 0..5 {
            let delay = indicator.show_next_frame(now);
            seen.push(indicator.current_frame().unwrap().index);
            now += delay;
        }
        assert_eq!(seen, [0, 1, 2, 3, 4]);
    }

    #[test]
    fn the_percentage_is_rounded_half_away_from_zero() {
        assert_eq!(indicator(Settings::default(), 0.0).percentage_text(), "0%");
        assert_eq!(
            indicator(Settings::default(), 0.425).percentage_text(),
            "43%"
        );
        assert_eq!(
            indicator(Settings::default(), 1.0).percentage_text(),
            "100%"
        );
    }
}
