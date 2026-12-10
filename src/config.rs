// SPDX-License-Identifier: GPL-3.0

//! The settings as COSMIC keeps them: a `cosmic-config` entry (`~/.config/cosmic/<APP_ID>/v1/`), where the extension
//! uses GSettings. The keys and defaults are those of [`Settings`]; this is only the shape that `cosmic-config` reads
//! and writes, and the way back.

use cosmic::cosmic_config::cosmic_config_derive::CosmicConfigEntry;
use cosmic::cosmic_config::{self, CosmicConfigEntry};
use cosmic_ext_applet_runcat::settings::{DisplayingItems, Settings};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, CosmicConfigEntry)]
#[serde(default)]
#[version = 1]
pub struct Config {
    pub idle_threshold: u8,
    pub displaying_items: DisplayingItems,
    pub invert_speed: bool,
    pub smooth_speed_changes: bool,
    pub custom_system_monitor: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self::from(&Settings::default())
    }
}

impl From<&Settings> for Config {
    fn from(settings: &Settings) -> Self {
        Self {
            idle_threshold: settings.idle_threshold,
            displaying_items: settings.displaying_items,
            invert_speed: settings.invert_speed,
            smooth_speed_changes: settings.smooth_speed_changes,
            custom_system_monitor: settings.custom_system_monitor.clone(),
        }
    }
}

impl From<Config> for Settings {
    fn from(config: Config) -> Self {
        Self {
            // the threshold is a percentage
            idle_threshold: config.idle_threshold.min(100),
            displaying_items: config.displaying_items,
            invert_speed: config.invert_speed,
            smooth_speed_changes: config.smooth_speed_changes,
            custom_system_monitor: config.custom_system_monitor,
        }
    }
}

impl Config {
    /// The settings that are kept, or the defaults (with a word on stderr for what could not be read).
    pub fn load(app_id: &str) -> Settings {
        let Ok(context) = cosmic_config::Config::new(app_id, Self::VERSION) else {
            return Settings::default();
        };
        match Self::get_entry(&context) {
            Ok(config) => config.into(),
            Err((errors, config)) => {
                for error in errors {
                    eprintln!("{app_id}: setting not read: {error}");
                }
                config.into()
            }
        }
    }

    /// Keeps the settings.
    pub fn save(app_id: &str, settings: &Settings) {
        let Ok(context) = cosmic_config::Config::new(app_id, Self::VERSION) else {
            return;
        };
        if let Err(error) = Self::from(settings).write_entry(&context) {
            eprintln!("{app_id}: settings not kept: {error}");
        }
    }
}
