# Knowledge

## Device

- `aarch64-unknown-linux-gnu`, glibc 2.34. Plugins are compiled for Cortex-A76; the vendor's toolchain names Cortex-A55 beside it.
- Plugins go to `/root/.lv2`.
- A block of 16 frames lasts 333 µs.

## What the device reads from a description

- `dg:*Block` sorts the block list, before any LV2 class. The list groups the classes:
  - Amp & Cabs: `Amp`, `Cab`
  - Delays & Reverbs: `Delay`, `Reverb`
  - Overdrive & Distortion: `Distortion`, `Fuzz`, `Overdrive`
  - EQs, Filters & Dynamics: `Dynamic`, `Equalizer`, `Filter`
  - Loaders & Utilities: `Loader`, `Utility`
  - Modulation, Synth & Pitch: `Modulation`, `Pitch`, `Synth`
- `dg:betterSuitedFor` tells bass and guitar blocks apart.
- `lv2:shortName` replaces a long name, with at most 16 characters.
- `dg:expressionPedalControl` offers one control to the pedal when the block is loaded.
- `licns:uri <urn:darkglass:pablito>` marks a licensed plugin as free.
- `pset:Preset` entries are shown as templates, sorted by URI.

## When the device activates and resets a plugin

Read from the source of `mod-host` and `mod-connector`, and confirmed with both on a PC.

| Event | Plugin sees |
| - | - |
| Loading | one activation, never repeated |
| Preset change, or a mono chain turning stereo | the reset trigger in a run of 0 frames |
| Return to defaults | the same, but only if a value changes |
| Scene change | new values, no reset |

- The values of a scene nearly always arrive in one block. About 1 change in 400 was split over two. Bypass may come in another block.
- The host sends tempos from 20 to 300 BPM. The vendor documents 40 to 300.

## Rust and Nix

- `generic_const_exprs` needs nightly. Every crate that uses `export!`, `Context::buffers`, `Rig` or `Block` enables it. It also needs the old trait solver, so builds use the next one for coherence only: `-Znext-solver=coherence`.
- The shells set `MIRIFLAGS=-Zmiri-deterministic-floats`. It keeps Miri from adding random rounding to functions such as `sin`.
- Name a local checkout by path or `git+file:`. `path:` copies `target/`.
- To build a project against a local checkout, patch the crates in `.cargo/config.toml`. `--config` does not reach the cargo that the xtask starts.
- Flags of a `[target]` table in `.cargo/config.toml` replace those of `[build]`.
