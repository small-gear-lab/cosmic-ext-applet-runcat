# cosmic-ext-applet-runcat

A panel applet for the [COSMIC](https://system76.com/cosmic) desktop: a cat that runs faster as the CPU gets busier,
and sleeps when it is idle. It is [RunCat for GNOME Shell](https://github.com/win0err/gnome-runcat) written again in
Rust for libcosmic.

## Status

The logic (how the speed follows the CPU use, the smoothing, the choice of the frame) is a translation of the
extension, and is tested. The applet draws the cat and the percentage in the panel; a click opens the settings popup
(what to show, the idle threshold, inverted speed, smoothing, and a way to the system monitor), and the settings are
kept with `cosmic-config`. It compiles, passes the checks, and has been tried in a running COSMIC session (Epoch 1.12.0
on Ubuntu 26.04, on a real machine): the cat runs in the panel, the popup opens where it should, and the settings are kept
after a restart.

Not translated from the extension: a custom system monitor command (the setting exists in the code and in
`cosmic-config`, but the popup has no field for it), and the translations of the interface.

## What it does

- Reads the CPU use from `/proc/stat` every three seconds.
- Runs a cycle of five frames in 1100 ms when the CPU is idle and in 250 ms when it is fully used, and changes
  the speed smoothly, not at once.
- Shows a sleeping cat when the use is at or below the idle threshold.

## Build

Needs a Rust toolchain of 1.93 or later, and the development files that libcosmic's applet toolkit builds
against (Wayland, xkbcommon, and the like).

```
cargo build --release
scripts/check.sh      # fmt, clippy and the tests
just install          # /usr by default: the program, the entry for the panel, the icon (rootdir= and prefix= change that)
```

libcosmic is pinned to the revision that COSMIC Epoch 1.12.0 is built with.

## License

GPL-3.0, the license of RunCat for GNOME Shell, which the program is derived from (see [LICENSE](LICENSE) and
[NOTICE](NOTICE)). The cat images in `res/cat/` are those of
[menubar_runcat](https://github.com/Kyome22/menubar_runcat) by Takuto Nakamura, under the Apache License 2.0
([LICENSE-APACHE](LICENSE-APACHE)), unchanged.
