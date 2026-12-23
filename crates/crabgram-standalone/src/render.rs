//! Draws a preview of a block settings page: the plugin's styling images, else built-in widgets.

mod cache;
pub mod canvas;
mod chrome;
mod hit;
pub mod look;
mod pixels;
mod renderer;
mod state;
mod stock;
#[cfg(test)]
mod tests;
pub mod text;

pub use canvas::screen_size;
pub use pixels::{blit, resized};
pub use renderer::{Images, Renderer, Scene, load_images, styled_dots};
pub use state::State;
