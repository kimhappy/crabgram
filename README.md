# crabgram

Write LV2 plugins for the Darkglass Anagram in Rust.

## Features

- **Controls:** `f32`, integer, `bool` and `Choice` fields, with range, unit, quick pot, expression pedal and more. Outputs drive meters and animated images.
- **Host:** inactive and blocked inputs, value requests, tempo, categories, presets.
- **Styling:** images, sprites, overlays and layout, checked at build time.
- **Tests:** a harness that runs the real LV2 entry points and fails on heap use, clicks and stale state.
- **Tools:** `bundle`, `check` and `deploy` over SSH, and a native standalone app with the same screen.
- **Extras:** `crabgram-dsp` for signal processing, `crabgram-art` for images drawn in code.

## Prerequisites

- Linux on x86-64 or ARM64, or macOS on Apple silicon
- [Nix](https://nixos.org/download)
- [uv](https://docs.astral.sh/uv/) for the `uvx` below. Without it, run `nix shell nixpkgs#copier --command copier` in place of `uvx copier`.

## Start from a template

```sh
uvx copier copy gh:kimhappy/crabgram my_plugin
cd my_plugin && git init && git add -N flake.nix
```

Nix sees only tracked files: run `git add flake.lock` after the first `nix develop`.

The README of the new project lists its commands. `cargo doc --open --features crabgram/testing` in its shell builds the reference.

To add tools to the shells, write this in `flake.nix`:

```nix
devShells = crabgram.lib.devShells (pkgs: { packages = [ pkgs.python3 ]; });
```

To draw images in code, add `crabgram-art` to the xtask and give `Project::ASSETS` a `Prepare` step.

## Example

```rust
#![feature(generic_const_exprs)]

use crabgram::prelude::*;

#[derive(Controls)]
pub struct Params {
    #[control(default = 0.0, min = -24.0, max = 12.0, unit = Decibel, quick_pot)]
    pub gain: f32,
}

pub struct Gain {
    gain: f32,
}

impl Plugin for Gain {
    type Controls = Params;

    const INFO: Info = info! {
        uri: c"https://example.com/plugins/gain",
        name: "Gain",
        description: "Turns the level up or down.",
        abbreviation: "GN",
        category: Utility,
        channels: 1,
    };

    fn new() -> Self {
        Self { gain: 1.0 }
    }

    fn run(&mut self, controls: &Params, context: &mut Context<'_, Self>) {
        let target = if context.is_enabled() {
            10.0_f32.powf(controls.gain / 20.0)
        } else {
            1.0
        };
        let start = if context.is_activated() { target } else { self.gain };
        let step = (target - start) / FRAMES as f32;
        let [samples] = context.buffers();

        samples
            .iter_mut()
            .zip(1..)
            .for_each(|(sample, frame)| *sample *= start + step * frame as f32);
        self.gain = target;
    }
}

export!(Gain);
```

## Presets

A project has a second crate, `xtask`, that builds the plugin. It also holds the presets:

```rust
impl Project for Xtask {
    type Plugin = Gain;

    fn presets() -> Vec<Preset<Params>> {
        vec![
            Preset::new("Quiet", Params { gain: -12.0 }),
            Preset::new("Loud", Params { gain: 6.0 }).with_comment("For a solo."),
        ]
    }
}
```

## Design

[docs/architecture.md](docs/architecture.md)

## License

GPLv3 or contact babtul21@gmail.com to purchase a license.

Fonts: the standalone app embeds Roboto Mono (Apache 2.0) and Barlow Condensed (OFL).
