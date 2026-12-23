# Knowledge

## Device

- Target: Darkglass Anagram, `aarch64-unknown-linux-gnu`.
- Plugins go to `/root/.lv2`.
- The glibc ceiling is 2.34, set by `DEVICE_GLIBC_VERSION` in `flake.nix`.
- A device build aborts on panic.

## What the device reads from the description

- The block list is sorted by the `dg:` class, before any LV2 class.
- `dg:betterSuitedFor` tells bass and guitar blocks apart.
- `lv2:shortName` replaces a long name. It holds 16 characters at most.
- `dg:expressionPedalControl` offers one control to the pedal when the block is loaded.
- `licns:uri <urn:darkglass:pablito>` marks a licensed plugin as free. Without it the device shows it as commercial.
- `pset:Preset` entries appear as templates, in the order of their URIs.

## Toolchain

- Nightly Rust, for `generic_const_exprs`.
- Builds use `-Znext-solver=coherence`.
- A crate that names `Counts::CHANNELS` or `Counts::PORTS` enables `#![feature(generic_const_exprs)]`.

## Nix

- Nix reads the project through git. Track `flake.nix` and `flake.lock`.
- For a local crabgram checkout, name it by path or `git+file:`, not `path:`, which copies `target/`.
