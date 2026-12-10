name := 'cosmic-ext-applet-runcat'
appid := 'io.github.small_gear_lab.CosmicExtAppletRuncat'

rootdir := ''
prefix := '/usr'

bin-dir := clean(rootdir / prefix / 'bin')
share-dir := clean(rootdir / prefix / 'share')
cargo-target-dir := env('CARGO_TARGET_DIR', 'target')

default: build-release

# Compile with the debug profile
build-debug *args:
    cargo build {{ args }}

# Compile with the release profile
build-release *args: (build-debug '--release' args)

# fmt, clippy and the tests (the check that CI runs)
check:
    scripts/check.sh

# The program, the entry that makes it an applet of the panel, and the icon: the first of the cats, as it is
install:
    install -Dm0755 {{ cargo-target-dir }}/release/{{ name }} {{ bin-dir }}/{{ name }}
    install -Dm0644 res/{{ appid }}.desktop {{ share-dir }}/applications/{{ appid }}.desktop
    install -Dm0644 res/cat/cat_0.svg {{ share-dir }}/icons/hicolor/scalable/apps/{{ appid }}.svg

uninstall:
    rm -f {{ bin-dir }}/{{ name }} {{ share-dir }}/applications/{{ appid }}.desktop {{ share-dir }}/icons/hicolor/scalable/apps/{{ appid }}.svg

clean:
    cargo clean
