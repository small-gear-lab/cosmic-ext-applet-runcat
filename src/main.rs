// SPDX-License-Identifier: GPL-3.0

mod app;

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<app::RunCat>(())
}
