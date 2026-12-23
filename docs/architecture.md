# Architecture

crabgram is a Cargo workspace plus a copier template. The workspace crates are in `crates/`.

## Crates

| Crate | Role |
| - | - |
| `crabgram` | The plugin API: `Plugin`, `Context`, `Info`, controls, port order, LV2 entry points (`export!`), host features, license check. The `testing` feature adds `Rig`, `Block`, `CountingAllocator`, test signals and measures. |
| `crabgram-macros` | `#[derive(Controls)]`, `#[derive(Choice)]` and `info!`. They follow a renamed dependency. `crabgram` re-exports them. |
| `crabgram-styling` | Typed Darkglass custom styling. It writes `styling.ttl` as Turtle, lays out widgets, finds styling problems, gives image sizes and reads or writes `ui.json`. `Drawing` lists and names every image of a block drawn in code, and `Styling::drawn` uses them all. |
| `crabgram-dsp` | Signal processing for plugins: `Ramp`, `Crossfade`, `Biquad`, `Equalizer`, `Division`, `DelayLine`, and functions such as `smooth_step`, `amplitude` and `frames`. It allocates only in constructors. |
| `crabgram-art` | `Canvas`, a pixel grid that an xtask draws and encodes as PNG. `block` has the tile, the frames and the sizes of the block icon, `screen` the art pixels of the settings screen, and `icon` the icons of the top bar buttons. It does not depend on `crabgram`. |
| `crabgram-build` | The xtask library. `run::<Project>()` gives `bundle`, `check`, `deploy` and `help`. |
| `crabgram-standalone` | The native app of every native bundle: the plugin on system audio devices under a preview of the block settings page. |

## Plugin crate (`crabgram`)

- `Plugin::INFO` holds the `Info` (URI, name, description, abbreviation, category, channels, and optionally the instrument).
- `Plugin::Controls` is a struct that derives `Controls`. Each field is a typed control: `f32`, integer, `bool` or a `Choice` enum.
- Port order is fixed: audio inputs, audio outputs, enabled, reset, controls in field order, tempo.
- `runtime/lv2` builds the LV2 C entry points. `runtime/host` handles host features and change requests. `runtime/licensing` is the license check, a no-op without the `licensing` feature.
- The sample rate is 48 kHz and the block is 16 frames (`anagram.rs`). The tempo range is 40 to 300 BPM.
- `testing` runs a plugin through the real LV2 entry points. It records control states, applies change requests, and fails on heap allocation or panic in `run`. `Rig::transition` measures the clicks of a change. `Rig::speed` times blocks.
- Features: `licensing`, `serde`, `testing`.

## Build (`crabgram-build`)

`project` is what an xtask says about its plugin. `command` parses and runs a command. `bundle` builds and assembles the output. `check` compares it with the plugin. `deploy` installs it.

1. The xtask describes the plugin once as a `Project`: the plugin, its images, styling and presets. `Project::presets` becomes `presets.ttl`.
2. `bundle` makes the LV2 bundle on a device shell and the standalone app on a native shell.
3. `check` validates styling, images and generated files. On a device build it also runs `sord_validate`, `lv2lint` and the ABI check. An error that `sord_validate` counts fails the check, although the tool itself exits with zero.
4. `deploy` is device only. It runs `check`, installs the bundle over one SSH connection and restarts the `jack2` and `lvgl-app` services. The bundle is unpacked beside the installed one, and the two are swapped once it is whole.

The ABI check allows only `libc.so.6`, `libm.so.6` and `ld-linux-aarch64.so.1`. It rejects a build-host runpath and the unwinder.

## Standalone (`crabgram-standalone`)

- `audio` runs devices, resamplers and ring buffers on a thread of its own. Denormals are flushed to zero while the plugin runs.
- `plugin` loads the library named by `CRABGRAM_PLUGIN` and runs it block by block.
- `render` draws the preview: the styling images over built-in widgets. It keeps each page's inputs and the parts that stay put, and redraws them only when they change. `render/look` holds the stock look: `widgets`, `bars`, `dots` and `menu`. `strip` is the device and settings bar, with its boxes in `field` and its drop-down list in `list`. `window` uses winit and softbuffer.

## Environment

- `flake.nix` defines three shells: native (`nix develop`), device (`nix develop .#anagram`, aarch64 cross build) and `licensing-lint`.
- `licensing-lint` lints the `licensing` feature. It holds the headers but not the license library, so nothing links in it.
- `nix/lv2.nix` collects the LV2 extension bundles. `nix/nickel.nix` and `nix/aarch64-linux-run` support the device build.
- `template/` is the copier template (`copier.yml`) for a plugin project: a plugin crate, an `xtask` crate, optional assets, flake and README. CI generates two projects from it and checks them against the crates of the same commit (`.github/check-template.sh`).
