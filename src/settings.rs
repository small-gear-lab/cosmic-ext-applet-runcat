// SPDX-License-Identifier: GPL-3.0

//! The settings and their defaults: `constants.js` and `schemas/*.gschema.xml` of RunCat for GNOME Shell.

use serde::{Deserialize, Serialize};

/// What the applet shows (`displayingItemNickToValue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DisplayingItems {
    CharacterAndPercentage,
    PercentageOnly,
    #[default]
    CharacterOnly,
}

impl DisplayingItems {
    /// In the order of the values of the schema's enum (0, 1, 2).
    pub const ALL: [Self; 3] = [
        Self::CharacterAndPercentage,
        Self::PercentageOnly,
        Self::CharacterOnly,
    ];

    /// Its place in [`Self::ALL`].
    #[must_use]
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&item| item == self).unwrap_or(0)
    }

    #[must_use]
    pub fn character(self) -> bool {
        matches!(self, Self::CharacterAndPercentage | Self::CharacterOnly)
    }

    #[must_use]
    pub fn percentage(self) -> bool {
        matches!(self, Self::CharacterAndPercentage | Self::PercentageOnly)
    }
}

/// The command of the system monitor that the menu opens. The extension runs `gnome-system-monitor -r`;
/// COSMIC's own is `cosmic-monitor`.
pub const SYSTEM_MONITOR_COMMAND: &str = "cosmic-monitor";

/// The keys of the schema, with its defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `idle-threshold`: below this percentage (0 to 100) of CPU use the cat sleeps.
    pub idle_threshold: u8,
    /// `displaying-items`
    pub displaying_items: DisplayingItems,
    /// `invert-speed`: the cat runs faster when the CPU is idle, and never sleeps.
    pub invert_speed: bool,
    /// `smooth-speed-changes`
    pub smooth_speed_changes: bool,
    /// `custom-system-monitor-enabled` and `custom-system-monitor-command`
    pub custom_system_monitor: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            idle_threshold: 0,
            displaying_items: DisplayingItems::default(),
            invert_speed: false,
            smooth_speed_changes: true,
            custom_system_monitor: None,
        }
    }
}

impl Settings {
    /// `systemMonitorCommand`
    #[must_use]
    pub fn system_monitor_command(&self) -> &str {
        self.custom_system_monitor
            .as_deref()
            .unwrap_or(SYSTEM_MONITOR_COMMAND)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_those_of_the_schema() {
        let settings = Settings::default();
        assert_eq!(settings.idle_threshold, 0);
        assert_eq!(settings.displaying_items, DisplayingItems::CharacterOnly);
        assert!(!settings.invert_speed);
        assert!(settings.smooth_speed_changes);
        assert_eq!(settings.system_monitor_command(), SYSTEM_MONITOR_COMMAND);
    }

    #[test]
    fn the_items_say_what_to_show() {
        assert!(DisplayingItems::CharacterAndPercentage.character());
        assert!(DisplayingItems::CharacterAndPercentage.percentage());
        assert!(!DisplayingItems::PercentageOnly.character());
        assert!(DisplayingItems::PercentageOnly.percentage());
        assert!(DisplayingItems::CharacterOnly.character());
        assert!(!DisplayingItems::CharacterOnly.percentage());
    }

    #[test]
    fn a_custom_system_monitor_replaces_the_default() {
        let settings = Settings {
            custom_system_monitor: Some("htop-in-a-terminal".to_owned()),
            ..Settings::default()
        };
        assert_eq!(settings.system_monitor_command(), "htop-in-a-terminal");
    }

    #[test]
    fn the_items_are_numbered_as_in_the_schema() {
        for (index, item) in DisplayingItems::ALL.iter().enumerate() {
            assert_eq!(item.index(), index);
        }
        assert_eq!(DisplayingItems::ALL[2], DisplayingItems::CharacterOnly);
    }
}
