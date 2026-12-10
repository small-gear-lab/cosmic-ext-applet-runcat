# cosmic-ext-applet-runcat

A panel applet for the [COSMIC](https://system76.com/cosmic) desktop: a cat that runs faster as the CPU gets busier,
and sleeps when it is idle. It is [RunCat for GNOME Shell](https://github.com/win0err/gnome-runcat) written again in
Rust for libcosmic.

## Status

The logic (how the speed follows the CPU use, the smoothing, the choice of the frame) is a translation of the
extension, and is tested. The applet draws the cat and the percentage in the panel. The settings (idle threshold,
what to show, inverted speed, smoothing, the system monitor to open) exist in the code but are not yet reachable
from the applet: there is no settings popup and nothing is saved. It has not been tried in a running COSMIC
session yet.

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
```

libcosmic is pinned to the revision that COSMIC Epoch 1.12.0 is built with.

## License

GPL-3.0, the license of RunCat for GNOME Shell, which the program is derived from (see [LICENSE](LICENSE) and
[NOTICE](NOTICE)). The cat images in `res/cat/` are those of
[menubar_runcat](https://github.com/Kyome22/menubar_runcat) by Takuto Nakamura, under the Apache License 2.0
([LICENSE-APACHE](LICENSE-APACHE)), unchanged.
