// SPDX-License-Identifier: GPL-3.0

//! The frames of the cat: `getSpritesPack` of `utils.js` of RunCat for GNOME Shell. The extension reads
//! `sprite-<n>-symbolic.svg` files from a directory for each state; here the six images are in the program.

use crate::indicator::CharacterState;

const RUNNING: [&[u8]; 5] = [
    include_bytes!("../res/cat/cat_0.svg"),
    include_bytes!("../res/cat/cat_1.svg"),
    include_bytes!("../res/cat/cat_2.svg"),
    include_bytes!("../res/cat/cat_3.svg"),
    include_bytes!("../res/cat/cat_4.svg"),
];

const SLEEPING: [&[u8]; 1] = [include_bytes!("../res/cat/cat_sleep.svg")];

/// The frames of a state, in the order they are shown.
#[must_use]
pub fn frames(state: CharacterState) -> &'static [&'static [u8]] {
    match state {
        CharacterState::Active => &RUNNING,
        CharacterState::Idle => &SLEEPING,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cat_runs_in_five_frames_and_sleeps_in_one() {
        assert_eq!(frames(CharacterState::Active).len(), 5);
        assert_eq!(frames(CharacterState::Idle).len(), 1);
    }

    #[test]
    fn every_frame_is_an_svg() {
        for state in [CharacterState::Active, CharacterState::Idle] {
            for frame in frames(state) {
                assert!(
                    std::str::from_utf8(frame)
                        .unwrap()
                        .trim_start()
                        .starts_with("<svg")
                );
            }
        }
    }
}
