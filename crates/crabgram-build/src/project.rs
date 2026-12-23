//! What an xtask says about its plugin: its styling, presets and images, and the step that draws
//! them.

use std::{io, path::Path};

use crabgram::{Control, Controls, Info, Plugin};
use crabgram_styling::Styling;

use crate::{command::Builtin, error::Error, preset::Preset};

type PrepareFn = fn(&Path) -> io::Result<()>;

/// A command of the xtask's own, such as drawing the images, given the asset directory: [`run`](crate::run)
/// runs it alone by its name, and before `bundle` or the commands of
/// [`with_before`](Self::with_before).
///
/// ```
/// use crabgram_build::{Builtin, Prepare};
///
/// const ART: Prepare = Prepare::new("art", |assets| std::fs::create_dir_all(assets))
///     .with_before(&[Builtin::Bundle, Builtin::Deploy]);
/// ```
///
/// A command named after a builtin or `help`, or starting with `-`, fails to compile:
///
/// ```compile_fail,E0080
/// const BUNDLE: crabgram_build::Prepare = crabgram_build::Prepare::new("bundle", |_| Ok(()));
///
/// let _ = BUNDLE;
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Prepare {
    pub(crate) command: &'static str,
    pub(crate) before: &'static [Builtin],
    run: PrepareFn,
}

impl Prepare {
    /// `run` as the command `command`, and before `bundle`.
    ///
    /// # Panics
    ///
    /// When `command` is `bundle`, `check`, `deploy`, `help` or starts with `-`; in a `const`,
    /// that fails to compile.
    #[must_use]
    pub const fn new(command: &'static str, run: fn(&Path) -> io::Result<()>) -> Self {
        assert!(
            !matches!(
                command.as_bytes(),
                b"bundle" | b"check" | b"deploy" | b"help" | [b'-', ..]
            ),
            "a prepare command cannot take the name of a builtin command or start with `-`"
        );

        Self {
            command,
            before: &[Builtin::Bundle],
            run,
        }
    }

    /// Runs it before `commands` instead.
    ///
    /// # Panics
    ///
    /// When `commands` lists `check` or `deploy` but not `bundle`, which would find the bundle
    /// stale; in a `const`, that fails to compile:
    ///
    /// ```compile_fail,E0080
    /// use crabgram_build::{Builtin, Prepare};
    ///
    /// const ART: Prepare = Prepare::new("art", |_| Ok(())).with_before(&[Builtin::Check]);
    ///
    /// let _ = ART;
    /// ```
    #[must_use]
    pub const fn with_before(self, commands: &'static [Builtin]) -> Self {
        assert!(
            lists(commands, Builtin::Bundle)
                || !(lists(commands, Builtin::Check) || lists(commands, Builtin::Deploy)),
            "a prepare step that runs before check or deploy must run before bundle too, or they \
             find the bundle stale"
        );

        Self {
            before: commands,
            ..self
        }
    }
}

const fn lists(commands: &[Builtin], builtin: Builtin) -> bool {
    match commands {
        [] => false,
        [first, rest @ ..] => *first as u8 == builtin as u8 || lists(rest, builtin),
    }
}

/// The directory of the images the styling names, and the step that draws them there, if any.
///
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
    /// The images in the absolute `directory`, with no step that draws them: [`assets!`] calls it.
    #[doc(hidden)]
    #[must_use]
    pub const fn at_absolute(directory: &'static str) -> Self {
        Self {
            directory,
            prepare: None,
        }
    }

    /// Draws the images with `prepare` first.
    #[must_use]
    pub const fn with_prepare(self, prepare: Prepare) -> Self {
        Self {
            prepare: Some(prepare),
            ..self
        }
    }
}

/// A plugin as the xtask sees it.
pub trait Project {
    /// The plugin type the `cdylib` exports.
    type Plugin: Plugin;

    /// Where the images the styling names live. Default: none.
    const ASSETS: Option<Assets> = None;

    /// Default: none, the stock look.
    #[must_use]
    fn styling() -> Styling {
        Styling::default()
    }

    /// The presets the Anagram lists as templates, in this order. Default: none.
    ///
    /// The standalone app ignores them.
    #[must_use]
    fn presets() -> Vec<Preset<<Self::Plugin as Plugin>::Controls>> {
        Vec::new()
    }
}

/// The [`Assets`] in `relative`, a directory of the package that calls it.
///
/// ```
/// const ASSETS: crabgram_build::Assets = crabgram_build::assets!("../asset");
/// ```
///
/// An absolute path fails to compile:
///
/// ```compile_fail
/// const ASSETS: crabgram_build::Assets = crabgram_build::assets!("/asset");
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

/// Runs the [`Prepare`] step of `P` in its asset directory, if it has one.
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
