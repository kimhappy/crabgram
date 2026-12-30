//! The xtask of a crabgram plugin.
//!
//! Describe the plugin as a [`Project`]. [`main!`] gives the xtask these commands, and a
//! [`Prepare`] step adds its own:
//!
//! | Command | Does |
//! | - | - |
//! | `bundle` | makes the LV2 bundle in the device shell, the standalone app in the native shell |
//! | `check` | compares the bundle with the plugin; for the device it also runs `sord_validate`, `lv2lint` and the ABI check |
//! | `deploy` | device only: runs `check`, installs the bundle over SSH and restarts the plugin services |
//! | `help` | lists the commands |
//!
//! They need the environment of the Nix shells of crabgram.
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
//! crabgram_build::main!(Xtask);
//! ```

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
    command::run,
    preset::Preset,
    problem::{BundleProblem, Problems, problems},
    project::{Assets, Prepare, Project},
};

/// The directory of the images in the bundle.
pub const ASSET_DIRECTORY: &str = "asset";
