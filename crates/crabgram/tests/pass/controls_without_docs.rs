//! For `missing_docs`.

#![deny(missing_docs)]

/// For `missing_docs`.
#[derive(crabgram::Controls)]
pub struct Params {
    #[allow(missing_docs)]
    pub level: f32,
    sync: bool,
}

fn main() {}
