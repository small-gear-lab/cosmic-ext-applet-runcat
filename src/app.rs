// SPDX-License-Identifier: GPL-3.0

//! The applet: draws what [`Indicator`] says and drives its two timers, as `extension.js` and the second half of
//! `indicator.js` of RunCat for GNOME Shell do with GLib's timeouts.

use std::time::{Duration, Instant};

use cosmic::Element;
use cosmic::app::{Core, Task};
use cosmic::iced::{Alignment, Length, Subscription};
use cosmic::widget;

use cosmic_ext_applet_runcat::cpu::{self, CpuStats};
use cosmic_ext_applet_runcat::indicator::{AnimationAction, Change, Indicator};
use cosmic_ext_applet_runcat::settings::Settings;
use cosmic_ext_applet_runcat::sprites;

const APP_ID: &str = "io.github.small_gear_lab.CosmicExtAppletRuncat";

/// `initDataRefreshSource`: the CPU is sampled every three seconds.
const CPU_SAMPLE_INTERVAL: Duration = Duration::from_secs(3);

/// The aspect ratio of the images (their viewBox is 388 by 250).
const CAT_ASPECT: f32 = 388.0 / 250.0;

pub struct RunCat {
    core: Core,
    indicator: Indicator,
    previous: Option<CpuStats>,
    started: Instant,
    /// `animationTimeoutId`: a pending frame is valid only while its generation is this one.
    generation: u64,
    timer_running: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    SampleCpu,
    Frame(u64),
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
            indicator: Indicator::new(Settings::default()),
            previous: None,
            started: Instant::now(),
            generation: 0,
            timer_running: false,
        };
        let action = app.indicator.update_animation_state(false, false);
        let task = app.apply(action);
        (app, task)
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }

    fn subscription(&self) -> Subscription<Message> {
        cosmic::iced::time::every(CPU_SAMPLE_INTERVAL).map(|_| Message::SampleCpu)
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
        }
    }

    fn view(&self) -> Element<'_, Message> {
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

        self.core.applet.autosize_window(row).into()
    }
}
