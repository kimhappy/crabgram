use std::{io, path::Path};

use crabgram::{Control, Controls, Info, Plugin};
use crabgram_styling::Styling;

use crate::{error::Error, preset::Preset};

type PrepareFn = fn(&Path) -> io::Result<()>;

/// An extra command that also runs before `bundle`.
#[derive(Clone, Copy, Debug)]
pub struct Prepare {
    pub(crate) command: &'static str,
    run: PrepareFn,
}

impl Prepare {
    /// `run` gets the asset directory.
    ///
    /// # Panics
    ///
    /// If `command` is a command of [`run`](crate::run) or starts with `-`.
    ///
    /// ```compile_fail,E0080
    /// const _: crabgram_build::Prepare = crabgram_build::Prepare::new("bundle", |_| Ok(()));
    /// ```
    #[must_use]
    pub const fn new(command: &'static str, run: fn(&Path) -> io::Result<()>) -> Self {
        assert!(
            !matches!(
                command.as_bytes(),
                b"bundle" | b"check" | b"deploy" | b"help" | [b'-', ..]
            ),
            "a prepare command cannot take the name of a builtin command or start with `-`"
        );

        Self { command, run }
    }
}

/// ```
/// use crabgram_build::{Assets, Prepare};
///
/// const ASSETS: Assets = crabgram_build::assets!("../asset")
///     .with_prepare(Prepare::new("art", |assets| {
///         std::fs::create_dir_all(assets)
///     }));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Assets {
    directory: &'static str,
    prepare: Option<Prepare>,
}

impl Assets {
    #[doc(hidden)]
    #[must_use]
    pub const fn at_absolute(directory: &'static str) -> Self {
        Self {
            directory,
            prepare: None,
        }
    }

    #[must_use]
    pub const fn with_prepare(self, prepare: Prepare) -> Self {
        Self {
            prepare: Some(prepare),
            ..self
        }
    }
}

pub trait Project {
    type Plugin: Plugin;

    const ASSETS: Option<Assets> = None;

    #[must_use]
    fn styling() -> Styling {
        Styling::default()
    }

    /// The templates on the device, in this order. The standalone app ignores them.
    #[must_use]
    fn presets() -> Vec<Preset<<Self::Plugin as Plugin>::Controls>> {
        Vec::new()
    }
}

/// A path from the package that calls it, never an absolute one.
///
/// ```compile_fail
/// crabgram_build::assets!("/asset");
/// ```
#[macro_export]
macro_rules! assets {
    ($relative:literal) => {{
        const {
            ::core::assert!(
                !::core::matches!($relative.as_bytes(), [b'/', ..]),
                "`assets!` takes a path relative to the package, not an absolute one"
            );
        }

        $crate::Assets::at_absolute(::core::concat!(
            ::core::env!("CARGO_MANIFEST_DIR"),
            "/",
            $relative
        ))
    }};
}

pub fn asset_directory<P: Project>() -> Option<&'static Path> {
    P::ASSETS.map(|it| Path::new(it.directory))
}

pub fn prepare_of<P: Project>() -> Option<Prepare> {
    P::ASSETS.and_then(|it| it.prepare)
}

pub fn prepare<P: Project>() -> Result<(), Error> {
    P::ASSETS
        .and_then(|assets| assets.prepare.zip(Some(assets.directory)))
        .map_or(Ok(()), |(prepare, directory)| {
            (prepare.run)(Path::new(directory)).map_err(|source| Error::Prepare {
                command: prepare.command,
                source,
            })
        })
}

pub const fn info<P: Project>() -> &'static Info {
    const { &<P::Plugin as Plugin>::INFO }
}

pub const fn package<P: Project>() -> &'static str {
    info::<P>().package()
}

pub const fn controls<P: Project>() -> &'static [Control] {
    <P::Plugin as Plugin>::Controls::CONTROLS
}
