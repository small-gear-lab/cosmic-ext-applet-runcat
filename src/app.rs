// SPDX-License-Identifier: GPL-3.0

//! The applet: draws what [`Indicator`] says and drives its two timers, as `extension.js` and the second half of
//! `indicator.js` of RunCat for GNOME Shell do with GLib's timeouts, and has the settings popup that
//! `prefs.js` of the extension is. The way a popup is made follows the applet example of libcosmic.

use std::process::Command;
use std::time::{Duration, Instant};

use cosmic::Element;
use cosmic::app::{Core, Task};
use cosmic::iced::window::Id;
use cosmic::iced::{Alignment, Length, Rectangle, Subscription};
use cosmic::surface::action::{LiveSettings, app_popup, destroy_popup};
use cosmic::widget::dropdown::popup_dropdown;
use cosmic::widget::{self, settings};

use cosmic_ext_applet_runcat::cpu::{self, CpuStats};
use cosmic_ext_applet_runcat::indicator::{AnimationAction, Change, Indicator};
use cosmic_ext_applet_runcat::settings::{DisplayingItems, Settings};
use cosmic_ext_applet_runcat::sprites;

use crate::config::Config;

const APP_ID: &str = "io.github.small_gear_lab.CosmicExtAppletRuncat";

/// `initDataRefreshSource`: the CPU is sampled every three seconds.
const CPU_SAMPLE_INTERVAL: Duration = Duration::from_secs(3);

/// The aspect ratio of the images (their viewBox is 388 by 250).
const CAT_ASPECT: f32 = 388.0 / 250.0;

/// The names of the display items, in the order of [`DisplayingItems::ALL`].
const ITEM_LABELS: [&str; 3] = [
    "Character and percentage",
    "Percentage only",
    "Character only",
];

pub struct RunCat {
    core: Core,
    indicator: Indicator,
    previous: Option<CpuStats>,
    started: Instant,
    /// `animationTimeoutId`: a pending frame is valid only while its generation is this one.
    generation: u64,
    timer_running: bool,
    popup: Option<Id>,
}

#[derive(Debug, Clone)]
pub enum Message {
    SampleCpu,
    Frame(u64),
    PopupClosed(Id),
    Surface(cosmic::surface::Action<Message>),
    ConfigChanged(Box<Config>),
    SetDisplayingItems(usize),
    SetIdleThreshold(u8),
    SetInvertSpeed(bool),
    SetSmoothSpeedChanges(bool),
    OpenSystemMonitor,
}

/// The rectangle of the button in whole pixels, for the popup to be anchored to: `bounds` moved by the offset of the
/// window. `None` for a rectangle that is not a position on the screen (negative, or not a number).
fn anchor_rect(bounds: Rectangle, offset_x: f32, offset_y: f32) -> Option<Rectangle<i32>> {
    let rect = Rectangle {
        x: bounds.x - offset_x,
        y: bounds.y - offset_y,
        width: bounds.width,
        height: bounds.height,
    }
    .snap()?;
    let whole = |pixels: u32| i32::try_from(pixels).ok();
    Some(Rectangle {
        x: whole(rect.x)?,
        y: whole(rect.y)?,
        width: whole(rect.width)?,
        height: whole(rect.height)?,
    })
}

impl RunCat {
    fn now_ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    /// What the indicator asks of the timer: `stopAnimation()` or `showNextFrame()`.
    fn apply(&mut self, action: AnimationAction) -> Task<Message> {
        match action {
            AnimationAction::Stop { .. } => {
                self.generation += 1;
                self.timer_running = false;
                Task::none()
            }
            AnimationAction::Restart => {
                self.generation += 1;
                self.show_next_frame()
            }
            AnimationAction::Keep => Task::none(),
        }
    }

    /// `showNextFrame`: shows the frame and arms the timer for the next one.
    fn show_next_frame(&mut self) -> Task<Message> {
        let delay_ms = self.indicator.show_next_frame(self.now_ms());
        let delay_ms = if delay_ms.is_finite() {
            delay_ms
        } else {
            1000.0
        };
        self.timer_running = true;
        let generation = self.generation;
        cosmic::task::future(async move {
            tokio::time::sleep(Duration::from_secs_f64(delay_ms / 1000.0)).await;
            Message::Frame(generation)
        })
    }

    /// A setting was changed in the popup: keep it, and let the animation follow.
    fn setting_changed(&mut self, change: Change) -> Task<Message> {
        Config::save(APP_ID, &self.indicator.settings);
        let action = self.indicator.changed(change, self.timer_running);
        self.apply(action)
    }

    /// `trySpawnCommandLine` of the extension: the command line is split at spaces, there is no shell.
    fn open_system_monitor(&self) {
        let command = self.indicator.settings.system_monitor_command().to_owned();
        let mut words = command.split_whitespace();
        let Some(program) = words.next() else {
            return;
        };
        match Command::new(program).args(words).spawn() {
            // the child is waited for, so that it does not stay a zombie when it ends
            Ok(mut child) => {
                std::thread::spawn(move || {
                    if let Err(error) = child.wait() {
                        eprintln!("{APP_ID}: waiting for the system monitor: {error}");
                    }
                });
            }
            Err(error) => eprintln!("{APP_ID}: cannot run `{command}`: {error}"),
        }
    }

    /// The cat and the percentage, as the panel shows them.
    fn panel_content(&self) -> Element<'_, Message> {
        let (_, height) = self.core.applet.suggested_size(true);
        let height = f32::from(height);

        let mut row = widget::Row::new().align_y(Alignment::Center).spacing(4);

        if self.indicator.settings.displaying_items.character()
            && let Some(frame) = self.indicator.current_frame()
            && let Some(bytes) = sprites::frames(frame.state).get(frame.index).copied()
        {
            let handle = widget::icon::from_svg_bytes(bytes).symbolic(true);
            row = row.push(
                widget::icon::icon(handle)
                    .width(Length::Fixed(height * CAT_ASPECT))
                    .height(Length::Fixed(height)),
            );
        }

        if self.indicator.settings.displaying_items.percentage() {
            row = row.push(self.core.applet.text(self.indicator.percentage_text()));
        }

        row.into()
    }

    /// `prefs.js` of the extension: what the cat shows, the idle threshold, the inverted speed, the smoothing, and
    /// the way to the system monitor.
    fn settings_view(&self) -> Element<'_, Message> {
        let settings_now = &self.indicator.settings;
        let popup_id = self.popup.unwrap_or(Id::NONE);

        let threshold = widget::Row::new()
            .align_y(Alignment::Center)
            .spacing(8)
            .push(
                widget::slider(
                    0..=100u8,
                    settings_now.idle_threshold,
                    Message::SetIdleThreshold,
                )
                .width(Length::Fixed(140.0)),
            )
            .push(widget::text(format!("{}%", settings_now.idle_threshold)));

        let content = widget::list_column()
            .add(settings::item(
                "Show",
                popup_dropdown(
                    &ITEM_LABELS,
                    Some(settings_now.displaying_items.index()),
                    Message::SetDisplayingItems,
                    popup_id,
                    Message::Surface,
                    |message| message,
                ),
            ))
            .add(settings::item("Idle threshold", threshold))
            .add(settings::item(
                "Invert speed",
                widget::toggler(settings_now.invert_speed).on_toggle(Message::SetInvertSpeed),
            ))
            .add(settings::item(
                "Smooth speed changes",
                widget::toggler(settings_now.smooth_speed_changes)
                    .on_toggle(Message::SetSmoothSpeedChanges),
            ))
            .add(
                widget::button::standard("Open system monitor")
                    .on_press(Message::OpenSystemMonitor),
            );

        self.core.applet.popup_container(content).into()
    }
}

impl cosmic::Application for RunCat {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: Self::Flags) -> (Self, Task<Message>) {
        let mut app = Self {
            core,
            indicator: Indicator::new(Config::load(APP_ID)),
            previous: None,
            started: Instant::now(),
            generation: 0,
            timer_running: false,
            popup: None,
        };
        let action = app.indicator.update_animation_state(false, false);
        let task = app.apply(action);
        (app, task)
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            cosmic::iced::time::every(CPU_SAMPLE_INTERVAL).map(|_| Message::SampleCpu),
            // what was changed outside this applet (another instance in the dock, `cosmic-config` by hand)
            self.core
                .watch_config::<Config>(APP_ID)
                .map(|update| Message::ConfigChanged(Box::new(update.config))),
        ])
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SampleCpu => match cpu::read_stats() {
                Ok(now) => {
                    let mut task = Task::none();
                    if let Some(previous) = self.previous {
                        self.indicator
                            .set_cpu_usage(cpu::utilization(previous, now));
                        let action = self.indicator.changed(Change::CpuUsage, self.timer_running);
                        task = self.apply(action);
                    }
                    self.previous = Some(now);
                    task
                }
                Err(error) => {
                    eprintln!("{APP_ID}: {error}");
                    Task::none()
                }
            },
            Message::Frame(generation) if generation == self.generation => self.show_next_frame(),
            Message::Frame(_) => Task::none(),
            Message::PopupClosed(id) => {
                if self.popup == Some(id) {
                    self.popup = None;
                }
                Task::none()
            }
            Message::Surface(action) => cosmic::task::message(cosmic::Action::Surface(action)),
            Message::ConfigChanged(config) => {
                let new_settings = Settings::from(*config);
                if new_settings == self.indicator.settings {
                    return Task::none();
                }
                self.indicator.settings = new_settings;
                let action = self
                    .indicator
                    .update_animation_state(true, self.timer_running);
                self.apply(action)
            }
            Message::SetDisplayingItems(index) => {
                if let Some(&items) = DisplayingItems::ALL.get(index) {
                    self.indicator.settings.displaying_items = items;
                }
                self.setting_changed(Change::DisplayingItems)
            }
            Message::SetIdleThreshold(percent) => {
                self.indicator.settings.idle_threshold = percent;
                self.setting_changed(Change::IdleThreshold)
            }
            Message::SetInvertSpeed(on) => {
                self.indicator.settings.invert_speed = on;
                self.setting_changed(Change::InvertSpeed)
            }
            Message::SetSmoothSpeedChanges(on) => {
                self.indicator.settings.smooth_speed_changes = on;
                self.setting_changed(Change::SmoothSpeedChanges)
            }
            Message::OpenSystemMonitor => {
                self.open_system_monitor();
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let popup = self.popup;
        let button = widget::button::custom(self.panel_content())
            .class(cosmic::theme::Button::AppletIcon)
            .on_press_with_rectangle(move |offset, bounds| {
                if let Some(id) = popup {
                    Message::Surface(destroy_popup(id))
                } else {
                    Message::Surface(app_popup::<RunCat>(
                        |_| LiveSettings::default(),
                        move |state: &mut RunCat| {
                            let new_id = Id::unique();
                            state.popup = Some(new_id);
                            let parent = state.core.main_window_id().unwrap_or(Id::NONE);
                            let mut popup_settings = state
                                .core
                                .applet
                                .get_popup_settings(parent, new_id, None, None, None);
                            if let Some(rect) = anchor_rect(bounds, offset.x, offset.y) {
                                popup_settings.positioner.anchor_rect = rect;
                            }
                            popup_settings
                        },
                        Some(Box::new(|state: &RunCat| {
                            state.settings_view().map(cosmic::Action::App)
                        })),
                    ))
                }
            });
        self.core.applet.autosize_window(button).into()
    }
}
