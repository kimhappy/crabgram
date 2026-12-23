# Decisions

## Nix shells for every build

- Chosen: native and device shells in `flake.nix`.
- Why: the device toolchain, cross gcc and LV2 tools come pinned.
- Changes the answer: a device toolchain that needs no Nix.

## Plugin projects start from a copier template

- Chosen: `uvx copier copy gh:kimhappy/crabgram`.
- Why: the project needs a nightly toolchain, an xtask and a flake that match the crates.
- A change to the crates changes the template in the same commit series.

## `generic_const_exprs`

- Chosen: array lengths come from the plugin, `[(); P::CHANNELS]:`, on a nightly pinned by date.
- Why: a wrong channel or port count is a compile error, and buffers need no heap.
- `DelayLine` sizes its array to the next power of two in its type.
- Rejected: `Vec` and slices checked at run time.
- Changes the answer: the feature is removed from Rust, or `min_generic_const_args` covers these uses.

## Darkglass categories only

- Chosen: `Category` holds the 15 block classes of the Darkglass ontology a plugin may take.
- Why: the device sorts its block list by them. Some LV2 classes have no Darkglass counterpart.
- `SystemBlock` is left out, since it is for the blocks of the device itself.
- Rejected: LV2 classes translated to Darkglass classes.

## Presets are Rust values

- Chosen: `Project::presets` returns `Preset<Controls>`.
- Why: a removed or renamed control is a compile error. `check` finds a value out of its range.
- Their URIs hold a number, since the device sorts them by URI.
- Rejected: hand-written Turtle files.

## No file parameters, LV2 Worker or pre-run notice

- Chosen: crabgram does not offer them.
- Why: no plugin needs them, and each adds a second thread or saved state beside the controls.
- A call with zero frames does no audio work, so the pre-run of the host is safe already.
- Changes the answer: a plugin that loads files on the device.

## A `run` of another length does nothing

- Chosen: `run` returns at once unless it gets zero frames or one whole block.
- Why: the buffers are arrays of one block, so another length would reach past them.
- Rejected: a `debug_assert!`, which a release build drops.

## Shared code moves into crates

- Chosen: `crabgram-dsp` and `crabgram-art` beside `crabgram`.
- Why: plugins held copies that drifted apart. A plugin that needs none does not build them.
- A block that would change the sound of a plugin stays in that plugin.

## Tests use rstest

- Chosen: every test is `#[rstest]`. Inputs that vary are `#[case]` or `#[values]`.
- Why: each case is reported by name, and one failing case does not hide the others.
- The compile-fail tests stay one `trybuild` run, which shares its build.

## Heap-free, panic-free `run`

- Chosen: the test harness fails a `run` that allocates or panics.
- Why: `run` is real-time on the device. A device build aborts on panic and the ABI check rejects the unwinder.

## Styling is typed and checked at build time

- Chosen: Rust types write `styling.ttl`. `check` finds mistakes without building the device image.
- Why: a wrong Turtle file would only show on the device.

## Default deploy host `root@192.168.51.1`

- Chosen: the fixed address of the device (`DEVICE_HOST`). `--host` overrides it.
- Rejected: the host name `anagram`.

## Standalone app for native bundles

- Chosen: a native app that loads the same plugin library and draws the same screen.
- Why: the plugin can be tried without the device.

## Licensing

- GPLv3, or a purchased license on request.

## Changes without clicks (2026-12-23)

- Chosen: `Ramp` follows a fifth-order curve. The value, the slope and the curvature carry on when the target changes.
- Why: a straight ramp has a corner at each end, and a corner is heard as a click.
- Chosen: `Biquad::move_to` moves the coefficients sample by sample over a block.
- Why: coefficients that change once per block step the output.
- Chosen: `Crossfade::straight` stays for crossfades that belong to the sound of a plugin, such as the steps of a sequencer. `Crossfade::eased` is for changes the player makes.
- Chosen: `Rig::transition` measures the largest bend of the output around a change, and `Transition::clicks` compares it with steady playing.
- Rejected: a one-pole follower (`glide`). It starts with a corner and takes long to arrive.
- Rejected: longer straight ramps. They lower the corner but keep it.
- Cost: a gain turned back halfway runs on a little before it turns.
- Would change if: a control has to arrive in a few samples.

## A completely drawn block names its images through `Drawing` (2026-12-23)

- Chosen: `Drawing` is an enum of every image. It gives the paths, and `Styling::drawn` gives the styling that uses them.
- Why: two plugins repeated the same names, styling and image lists. An xtask now matches each `Drawing` to its picture, and the compiler reports a missing one.
- Rejected: a trait with one method per image. It says the same with more code.
- Kept in the plugins: fonts, materials, headings and widgets, since they are the look.
- Would change if: a drawn block needs other images than these. `Styling::drawn` can already be changed with the builder methods.

## A shell of its own for the licensing lint (2026-12-23)

- Chosen: `licensing-lint` in `flake.nix`, with the headers the binding needs and an empty library directory.
- Why: clippy never links, and the library needs a cross gcc built from source.
- Rejected: a cache for the device shell in CI. It hides the cost until the cache is dropped or refused.
- Would change if: a CI job has to link the license library.

## Host requests return nothing (2026-12-23)

- Chosen: `Context::set_state` and `Context::request_change` return nothing.
- Why: every plugin ignored the result, and there is nothing to do with it. A refused request goes to the host again at the next call.
- Rejected: a `Result` that each call has to discard.
- Would change if: a plugin has to act differently on a host without these features.
