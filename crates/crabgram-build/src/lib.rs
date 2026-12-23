//! Assemble, check and deploy the LV2 bundle of a crabgram plugin, or build its standalone app,
//! from an xtask.
//!
//! Describe the plugin once as a [`Project`]. [`run`] gives the xtask these commands, and a
//! [`Prepare`] step of its [`Assets`] one more:
//!
//! | Command | Does |
//! | - | - |
//! | `bundle` | device: LV2 bundle; native: standalone app |
//! | `check` | checks the styling, images and generated files; device also runs `sord_validate`, `lv2lint`, the ABI check |
//! | `deploy` | device only: runs `check`, installs the bundle over SSH and restarts the plugin services |
//! | `help` | lists the commands |
//!
//! ```no_run
//! use crabgram_build::Project;
//! # mod crabgram_gain {
//! #     use crabgram::{Context, Controls, Info, Plugin};
//! #     #[derive(Controls)] pub struct Params { gain: f32 }
//! #     pub struct Gain;
//! #     impl Plugin for Gain {
//! #         type Controls = Params;
//! #         const INFO: Info = crabgram::info! {
//! #             uri: c"urn:example:gain",
//! #             name: "Example Gain",
//! #             description: "Gain.",
//! #             abbreviation: "GN",
//! #             category: Utility,
//! #             channels: 1,
//! #         };
//! #         fn new() -> Self { Self }
//! #         fn run(&mut self, _: &Params, _: &mut Context<'_, Self>) {}
//! #     }
//! # }
//!
//! struct Xtask;
//!
//! impl Project for Xtask {
//!     type Plugin = crabgram_gain::Gain;
//! }
//!
//! fn main() -> std::process::ExitCode {
//!     crabgram_build::run::<Xtask>()
//! }
//! ```
//!
//! # Workflow
//!
//! ```sh
//! nix develop --command cargo <alias> bundle            # native: standalone app in build/<package>/
//! nix develop .#anagram --command cargo <alias> bundle  # device: LV2 bundle
//! nix develop .#anagram --command cargo <alias> deploy  # `--host <ssh destination>` for another host
//! ```
//!
//! - Nix reads the project through git, so `flake.nix` and `flake.lock` must be tracked: run
//!   `git add -N flake.nix` before the first `nix develop` and `git add flake.lock` after it.
//! - To extend both shells, call `crabgram.lib.devShells (pkgs: { packages = [ pkgs.python3 ]; })`.
//! - For a local crabgram checkout, name it in the flake by its path or `git+file:`, not `path:`,
//!   which copies `target/`, and patch the crates in `.cargo/config.toml`, not with `--config`.
//! - The native `bundle` builds the `crabgram-standalone` of the same crabgram checkout.
//!
//! # Images
//!
//! The bundle ships the images of [`Project::ASSETS`] in [`ASSET_DIRECTORY`]: the styling path
//! `asset/knob.png` names `knob.png` there. A [`Prepare`] step that draws them writes them with
//! [`write_assets`]; [`problems`] checks them.
//!
//! # Environment
//!
//! The Nix shells of the crabgram flake set these, but for `CARGO`, which cargo sets.
//!
//! | Variable | Used by | Holds |
//! | - | - | - |
//! | `BUNDLE_DIR` | `bundle`, `check`, `deploy` | the bundle directory, absolute or relative to the workspace root |
//! | `ANAGRAM_TARGET` | `bundle`, `check`, `deploy` | the device target triple, built with `cargo zigbuild`; unset for native |
//! | `PATCHELF_TOOL` | `bundle` (device) | `patchelf` |
//! | `LV2_BUNDLES` | `check` (device) | a directory of the ontologies the descriptions use |
//! | `SORD_VALIDATE_TOOL` | `check` (device) | `sord_validate` |
//! | `LV2LINT_TOOL` | `check` (device) | `lv2lint` |
//! | `LV2_EMULATOR` | `check` (device) | runs a device binary on the build host |
//! | `CARGO` | every command | the cargo that runs the xtask |
//! | `READELF_TOOL` | `check`, `deploy` (device), for the ABI check | `readelf` |
//! | `DEVICE_GLIBC_VERSION` | `bundle`, `check`, `deploy` (device) | the glibc version to link against |
//! | `NICKEL_LIB_DIR` | the build script of `crabgram` (device, licensed) | the directory of `libnickel.a` |
//! | `NICKEL_INCLUDE_DIR` | the build script of `crabgram` (device, licensed) | the directory of `libnickel.h` |
//! | `LV2_INCLUDE_DIR` | the build script of `crabgram` (device, licensed) | the directory of the LV2 headers |
//! | `LIBCLANG_PATH` | the build script of `crabgram` (device, licensed) | the directory of `libclang`, which binds the header |
//! | `HEADING_FONT`, `MONO_FONT`, `MONO_MEDIUM_FONT` | the compilation of `crabgram-standalone` (native `bundle`) | the TTF fonts |
//! | `ALSA_PLUGIN_DIR` | the standalone app at run time (Linux); set it where the app runs outside the shell | the ALSA plugin directory |

#![feature(error_reporter)]

mod abi;
mod assets;
mod bundle;
mod check;
mod command;
mod deploy;
mod error;
mod images;
mod preset;
mod problem;
mod project;
mod standalone;
mod tools;
mod turtle;

#[cfg(test)]
mod fixture;

pub use crate::{
    assets::write_assets,
    command::{Builtin, run},
    preset::Preset,
    problem::{BundleProblem, Problems, problems},
    project::{Assets, Prepare, Project},
};

/// The bundle directory of the images.
pub const ASSET_DIRECTORY: &str = "asset";
