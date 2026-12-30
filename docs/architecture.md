# Architecture

crabgram turns a Rust type into an LV2 plugin for the Darkglass Anagram. A project has two crates: the plugin, and an `xtask` that builds, checks and deploys it.

```mermaid
flowchart LR
    macros[crabgram-macros] --> core[crabgram]
    core --> dsp[crabgram-dsp]
    core --> styling[crabgram-styling]
    core --> build[crabgram-build]
    styling --> build
    styling --> app[crabgram-standalone]
    styling --> xtask
    core --> app
    core --> plugin([plugin crate])
    dsp --> plugin
    plugin --> xtask([xtask crate])
    build --> xtask
    art[crabgram-art] --> xtask
```

An arrow points from a crate to one that uses it.

| Crate | Role |
| - | - |
| `crabgram` | The plugin API, the LV2 runtime and the test harness |
| `crabgram-macros` | `#[derive(Controls)]`, `#[derive(Choice)]`, `info!`; re-exported by `crabgram` |
| `crabgram-dsp` | Ramps, crossfades, filters, an equalizer, delay lines, note lengths, gathered changes |
| `crabgram-styling` | The custom styling of a block: model, layout, problems, Turtle and `ui.json` |
| `crabgram-art` | A pixel canvas that draws styling images as PNG |
| `crabgram-build` | The commands of an xtask |
| `crabgram-standalone` | The native app: the plugin on system audio under a preview of its screen |

## Rules that must stay true

- `Plugin::run` neither allocates, locks nor panics. The device aborts on a panic.
- The sample rate is 48 kHz and a block is 16 frames (`anagram.rs`). Array lengths rest on both. `instantiate` refuses any other rate.
- Port order is fixed: audio inputs, audio outputs, enabled, reset, controls in field order, tempo. The binary, the Turtle files and the standalone app all take it from `port::Layout`.
- The plugin type is the only source of its description. Everything in a bundle is generated from it, from the `Project` and from the `Cargo.toml` of the plugin: package name, version, license, repository and first author.
- `template/` matches the crates of the same commit.

## Plugin (`crabgram`)

A plugin implements `Plugin`:

- `INFO` holds the URI, names, category, channels and licensing. `info!` checks them at compile time.
- `Controls` is a struct whose fields are the control ports: `f32`, an integer, `bool` or a `Choice` enum. `#[control(..)]` sets the options of a field. The derive checks each default against its range and makes one typed `Field` constant per control. The type of a `Field` decides what `Context` allows: writing an output, setting a state, requesting a change.
- `new` allocates. `run` gets the controls by reference and a `Context` with the audio, the status and the requests to the host.

`ControlProblem::of` holds the rules of a single control. The derive runs it at compile time, `serde` when it reads a control. Only the derive checks quick pots and rules across controls. `Info::problem` holds the rules of `info!`, at compile time only.

- The derive knows field types by name. Any other name, an alias too, is taken for a `Choice` enum.
- An integer range stays within ±2^24, where an `f32` still holds every integer.
- `quick_pot` goes on one input that is not hidden, `expression_pedal` on one that is neither hidden nor `blockable`.
- A scene holds the inputs that are neither `expensive` nor `blockable`.
- The LV2 minor version is 1000 × the Cargo major plus the Cargo minor. The micro version is the patch.

`Counts` derives `CHANNELS` and `PORTS` from the plugin, so buffers and port tables are arrays.

### One block (`runtime/lv2`)

```mermaid
flowchart TD
    run["run(frames)"] --> length{"0 or 16 frames,<br>ports connected?"}
    length -- no --> stop([return])
    length -- yes --> trigger[read the reset trigger]
    trigger --> empty{0 frames?}
    empty -- yes --> keep([remember a rising trigger])
    empty -- no --> reset["reset = trigger rose, one is remembered, or activated"]
    reset --> inputs[read the inputs, copy the audio in to out]
    inputs --> plugin[Plugin::run in place]
    plugin --> outputs[write the output controls, apply the license]
```

- A run of 0 frames plays no audio, but its reset is not lost.
- Nothing runs while a port is unconnected or two outputs share a buffer. This is checked once after a connection changes.
- Audio is processed in place. All inputs go through a scratch copy only if the host gives one channel's input the buffer of another channel's output.
- The plugin itself handles bypass; the runtime only passes the enabled port on.
- A sample that is not finite, or whose magnitude is above 1e6, enters as silence.
- Controls are clamped to their range, and the tempo to 40 to 300 BPM. A NaN reads as the default on a control, as 40 BPM on the tempo, and as off on the enabled and reset ports.
- `Context::is_reset` asks the plugin to forget its past. `Context::is_activated` also tells that nothing was heard before, so a fade can be skipped.

### Requests to the host (`runtime/host`)

- `set_state` and `request_change` may be called in every block. Only what differs from the last accepted request goes to the host.
- A value the input already holds is not requested.
- A refused request goes out again at the next call.
- An accepted change goes out again only after the input has moved.
- A reset forgets all requests.
- A `blockable` input takes `Normal`, `Inactive` or `Blocked`. Any other takes `Active` or `Inactive`.
- On a host without these features requests do nothing.

### Licensing (`runtime/licensing`)

The feature `licensing` links the license library of the device. Without it the same functions do nothing. `Info::licensing` decides whether a build uses it and whether the plugin counts as free. A free plugin asks for a license of its own URI first, then for the free license. Without a license the library silences the output after `run`.

### Tests (`testing`)

`Rig` drives a plugin through its real LV2 entry points and plays the host: it records states and applies requested changes.

- `process` runs one block, `play` many, and `feed` many with one setting over a continuing signal. `process_empty` runs 0 frames, as the host does for a preset change.
- `Rig` fails on any heap use in `run`. It needs `CountingAllocator` as the global allocator and fails without it, unless `without_heap_check` is called.
- `assert_no_click` changes the settings under a sine and compares the largest second difference of the output with steady playing. More than twice as much is a click. `Rig::transition` does it for any sequence of blocks.
- `assert_reset_starts_fresh` compares a used instance after a reset with a new one. If a gain glides after a reset, both blocks need the same value of it.
- In a test a panic unwinds. In the exported entry points it aborts.
- `Rig::speed` and `Rig::time` time blocks. `ColdCaches::chill`, called between blocks, writes 1 MiB to evict the data caches. It drops the code from the instruction cache only on aarch64 Linux. `pin_to_cpu` keeps the thread on one core, on Linux only.

## Signal processing (`crabgram-dsp`)

Lengths are in frames. Only constructors allocate.

- **`Ramp`** follows a fifth-order curve. Value, slope and curvature carry on when the target changes. The ramp ends exactly on the target, with slope and curvature zero. The curve is evaluated from the target back, so no error adds up.
- **`Crossfade`** is a share from 0 to 1, straight or along a smooth step.
- **`Biquad`** keeps its state in `f64`, since a pole near the unit circle amplifies rounding. While settled, it computes a block as matrix products of the inputs and the state. `move_to` interpolates the coefficients sample by sample over the next block; every filter between two stable ones is stable. Call `settle` after the last `move_to`, or the filter goes on sample by sample.
- **`Equalizer`** has a low shelf at 125 Hz, peaks at 250, 500, 1500 and 3000 Hz, and a high shelf at 6000 Hz. The peaks overlap, so their gains are the slider gains times the inverse of the overlap, within ±20 dB. Each peak then sits near its slider. Shelves take the slider gain as it is. Filters are designed once per block, and only while a slider moves.
- **`Gather`** takes a value that changes in parts over several blocks as one change. Unless the caller asks for the value at once, it takes it a fixed number of blocks after the first part, so a value in constant motion is still followed.
- **`DelayLine`** rounds the given length up to a power of two in its type and indexes with a mask. The given length has to cover the longest delay, one frame to interpolate and one block written ahead. The constructor touches every page, so `run` takes no page fault. It is never cleared: after a reset a plugin treats frames before `written()` as silence.

## Styling (`crabgram-styling`)

`Styling` is a typed model of the Darkglass custom styling. From it and the controls come:

- `layout`: the page and slot of each control.
- `problems`: mistakes the device would ignore silently.
- `images`: every image with the `Framing` it has to fit, meaning how it is cut into frames.
- `turtle` and `ui`: Turtle for the device, `ui.json` for the standalone app. Icons go into the main Turtle file, and `styling.ttl` exists only for a block image or block settings. `ui.json` holds only the block settings, so the app shows neither icons nor the block image.

`Drawing` lists every image of a block that draws its whole screen itself, and `Styling::drawn` uses them all. An xtask matches each `Drawing` to a picture.

### Layout

- A page has 6 slots. Widgets fill them in port order after the start padding of at most 5 slots. A hidden control takes none.
- A pin is an absolute slot over all pages, padding included. Other widgets flow around it.
- A list in a stock style may take 2 or 3 slots; one with images takes 1. One that crosses a page edge is a problem, not moved.

### Which look a control gets

1. The `Parameter` that styles the control: either images or one of the device's stock styles.
2. The default widget of its kind.
3. The stock look.

A `Parameter` without images, even one with only a pin, shows a stock widget on the background of the default widget. The overlays `blocked` and `inactive` follow `Context::set_state`; the host decides on `inUse` and `unavailable`. The value that `run` writes to an output animates its widget and its sprites on the block image.

### Images

- 8-bit RGBA PNGs at plain relative paths.
- An animated image is a strip of equal frames: minimum first, on before off, page 1 first.
- A control image has one frame per value; for an `f32`, at least two. The frames are square, at most 145 pixels.
- The block image has one frame, or two: on, then bypassed.

## Images drawn in code (`crabgram-art`)

A `Canvas` is drawn in art pixels and scaled by a whole number: 7 for the block icon, 2 for the settings screen. Nothing blends: a color replaces the pixel below.

## Build (`crabgram-build`)

An xtask implements `Project` (plugin, assets, styling, presets) and calls `main!`. This also adds a test that runs the `Prepare` step and finds no problems.

| Command | Does |
| - | - |
| `bundle` | runs the `Prepare` step, refuses problems, builds, writes the bundle |
| `check` | refuses problems, builds, and refuses a bundle that differs or is older |
| `deploy` | runs `check`, installs over one SSH connection, restarts `jack2` and `lvgl-app` |
| the `Prepare` step | writes the images, if the project draws them; `check` and `deploy` do not run it |

Problems cover the styling, the images, the control names, the presets, a package named like a file of the bundle, and files in `asset/` that the styling does not name.

The shell decides the target:

- Native: the plugin library, the standalone app under the name of the package, `ui.json`, and `asset/` if there are images. The app is built from the sources beside `crabgram-build`, with the file name of the library, the package name and the version compiled in.
- Device: `manifest.ttl`, `<package>.ttl`, `<package>.so`, and `styling.ttl`, `presets.ttl` and `asset/` if the project has them.

In the device shell `check` also runs:

- `sord_validate`.
- `lv2lint`, in an emulator.
- The ABI check: only `libc`, `libm` and the loader, no newer glibc than the device has, no runpath, no unwinder.

A deploy cannot leave half a plugin. The bundle is unpacked beside the installed one, with the manifest last. The two are swapped only if the manifest arrived. An interrupted swap is undone by the next deploy.

A device build rebuilds `std` with `cargo zigbuild`, and its flags replace `RUSTFLAGS`. `patchelf` removes the runpath and `libgcc_s`.

A preset holds the inputs the host saves: no outputs, and a `hidden` input only if it is `saved`.

## Standalone app (`crabgram-standalone`)

```mermaid
flowchart LR
    input[input device] --> ring[ring buffer] --> in[resampler] --> plugin[plugin, 16 frames] --> out[resampler] --> output[output device]
    window[window and strip] <-- "ports, requests" --> plugin
    window -- settings --> worker[audio thread]
    worker -- status --> window
```

- `audio`: a thread opens and closes the devices, so the window keeps drawing. Of several queued starts only the last one runs.
- `plugin`: loads the plugin library and acts as its LV2 host. Window and audio share the value and the state of each port in atomics. The instance survives a restart of the audio.
- `render`: draws the page from the styling images, and stock widgets where there are none. `layers` caches the background and the inputs of each page, and the fixed parts around them for the state shown last. A changed styled input redraws only the area its images reach. A page with a changed stock widget is drawn whole, since its text has no bounds.
- `strip`: the bar for devices, tempo and window scale.
- `compose` joins the strip and the screen, and `window` shows them. The first finger acts as the left mouse button.

### Audio

- The output callback pulls the input from the ring, runs the plugin in blocks and resamples to the device. Denormals are flushed to zero only inside it. Rust does not define code under that float mode; in practice only denormal results change.
- The two device clocks drift apart. The input resampler reads up to 0.5 % faster or slower to hold the ring at its target: 1.5 times the longest recent calls of both streams, plus two blocks. A ring over 2.5 times its target drops to it at once.
- The resampler is a Kaiser-windowed sinc over 32 frames of the lower rate on each side.
- The input always passes its resampler, the output only if the device does not run at 48 kHz.
- Without a working input the plugin runs on silence. A ring that runs empty gives silence until it is filled to its target.
- Two plugin channels on one output channel are averaged. Output is clipped to ±1, and a sample that is not finite becomes 0.

### Drawing

- Everything is drawn at the nearest scale at which the screen is a whole number of device pixels wide.
- Fixed drawings are SVG, rasterized once per scale. Knob arcs and faders are paths.
- Outputs are drawn over a cached layer of the inputs, since the plugin moves them.
- The app looks at the plugin every 16 ms while something moves, or while audio runs and an output shows. Otherwise it looks every 100 ms while audio runs, and waits for an event without audio.

## Environment

- `flake.nix` has three shells: native (`nix develop`), device (`.#anagram`) and `.#licensing-lint`. The last holds the headers for linting the `licensing` feature, but not the library.
- `nix/lv2.nix` collects the ontologies and adds the overlay properties missing from the vendor's.
- `nix/nickel.nix` compiles the LTO sections of the vendor's license library into an archive of machine code.
- `nix/aarch64-linux-run` runs device binaries on macOS.
- `template/` is a copier template. `.github/check-template.sh` generates projects from it and checks them against the crates of the same commit.

The shells set these variables. The xtask takes an empty one as unset; the build scripts do not.

| Variable | Holds |
| - | - |
| `BUNDLE_DIR` | the output directory |
| `ANAGRAM_TARGET` | the device triple; unset means native |
| `DEVICE_GLIBC_VERSION` | the newest glibc allowed |
| `LV2_BUNDLES` | the ontologies |
| `PATCHELF_TOOL`, `READELF_TOOL`, `SORD_VALIDATE_TOOL`, `LV2LINT_TOOL`, `LV2_EMULATOR` | the tools of `bundle` and `check` |
| `NICKEL_LIB_DIR`, `NICKEL_INCLUDE_DIR`, `LV2_INCLUDE_DIR`, `LIBCLANG_PATH` | what the `licensing` feature builds with |
| `HEADING_FONT`, `MONO_FONT`, `MONO_MEDIUM_FONT` | the fonts the standalone app embeds |
| `ALSA_PLUGIN_DIR` | the ALSA plugins of the standalone app on Linux |
