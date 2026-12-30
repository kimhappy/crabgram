# Decisions

## Language and API

### Array lengths come from the plugin

- Chosen: `generic_const_exprs`, on a nightly pinned in `flake.nix`.
- Why: a wrong channel or port count does not compile, and buffers need no heap.
- Rejected: `Vec` and slices checked at run time.
- Would change if: Rust drops the feature, or `min_generic_const_args` covers these uses.

### A `run` of another length does nothing

- Chosen: `run` returns unless it gets 0 or 16 frames.
- Why: buffers are arrays of one block, so another length would reach past them.
- Rejected: `debug_assert!`, which a release build drops.

### No file parameters, LV2 Worker or pre-run notice

- Why: each adds a second thread, or saved state beside the controls. The host's pre-run has 0 frames and does no audio work.
- Would change if: a plugin has to load files on the device.

### Darkglass categories only

- Chosen: the 15 block classes a plugin may take. `SystemBlock` belongs to the device.
- Why: the device sorts its list by them, and some LV2 classes have no counterpart.

### Host requests return nothing

- Why: a plugin cannot act on a refusal, and the request is repeated at the next call.
- Would change if: a plugin has to act differently on a host without these features.

### `Context::is_activated` stays beside `is_reset`

- Why: only before the first block is there no output to fade from, and a plugin cannot find this out itself.

### Broken samples are silenced at the input

- Chosen: a sample that is not finite, or whose magnitude is above 1e6, becomes zero for every plugin.
- Why: no signal is that loud. A larger one overflows inside a plugin, and its filters keep the result. Below the limit, a sum of fourth powers over a window still fits an `f32`.
- Rejected: clamping, which plays a broken sample at an extreme level.

### Presets are Rust values

- Why: a renamed control does not compile, and `check` finds a value out of range.
- Their URIs hold a number, as the device sorts by URI.

### Two shown inputs need different names

- Chosen: `bundle` and `check` refuse two inputs, or two outputs, that show the same name. An input and its meter may share one.
- Why: the player tells controls apart by name. LV2 asks only for different symbols.

## Signal processing

### Changes without clicks

- Chosen: ramps along a fifth-order curve, and filter coefficients that move sample by sample.
- Why: a corner or a step in a gain is heard as a click.
- Rejected: a one-pole follower, which starts with a corner and arrives late. Longer straight ramps, which keep the corner.
- Cost: a gain turned back halfway runs on a little first.

### Lengths are named by their unit

- Chosen: `frames(seconds)` and `blocks(seconds)`.
- Rejected: a type for each unit. Few lengths are in blocks, and each would need conversions.

### Shared code lives in crates of its own

- Why: copies in plugins drift apart. A plugin that needs none does not build them.

## Tests

### rstest everywhere

- Why: each case has a name, and one failure does not hide the others.
- The compile tests are two `trybuild` runs, one for failures and one for `tests/pass`, as the cases of a run share its build.

### `testing` checks what every plugin has to do

- Chosen: no heap use in `run`, no click on a change, a clean start after a reset.
- Rejected: limits on block times. Each plugin asks another question of its times.

## Build

### Nix shells for every build

- Why: the device toolchain, the cross gcc and the LV2 tools come pinned.

### Styling is typed and checked before the device sees it

- Why: the device ignores a mistake in Turtle without a word.

### The license library is built with a pinned gcc 15

- Chosen: the cross gcc of `nixpkgs-gcc15`. The zstd sections of the vendor's archive are repacked with zlib, which this gcc reads. `lv2lint` comes from the `aarch64-linux` packages and is emulated.
- Why: the binary cache holds all of them, so an update compiles nothing.
- Rejected: a gcc with zstd, which takes more than 10 minutes to build. `libnickel-gcc9.a`, which is another build of the library.
- Would change if: the vendor ships machine code.

### x86-64 builds of a project ask for x86-64-v3

- Chosen: the template sets it in `.cargo/config.toml`. The workspace of crabgram does not.
- Why: without hardware support `mul_add` is a function call per lane, too slow for real time. The output is the same bit for bit.
- Rejected: `target-cpu=native`, whose result may not run on another computer.

### The default deploy host is an address

- Chosen: `root@192.168.51.1`. `--host` overrides it.
- Rejected: the host name `anagram`.

## Standalone app

### It loads the same library and draws the same screen

- Why: a plugin can be tried without the device.

### Only an error that stops a stream is shown

- Why: cpal also reports overruns and a change of the default device, and the stream plays on.

### It opens at the largest scale that fits every display

- Why: the window can open on any of them. Wayland names no primary display, and X11 may report a false one.

### A swipe undoes what its press changed

- Why: LVGL, which draws the screen of the device, changes nothing when a press becomes a scroll.
- Not checked on the device.

### resvg stays at 0.48

- Why: newer versions change the pixels and add nothing the app uses.
- Would change if: a security advisory appears, or a drawing needs a newer SVG feature.
