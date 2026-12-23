//! Why a command failed.

use std::{
    io,
    path::{Path, PathBuf},
    process::ExitStatus,
};

use crate::{abi::AbiError, problem::Problems, tools::ToolError};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("usage: <{}bundle|check|deploy [--host <ssh destination>]|help>", prepare.map_or_else(String::new, |it| format!("{it}|")))]
    Usage { prepare: Option<&'static str> },
    #[error("unknown command `{command}`; run `help`")]
    UnknownCommand { command: String },
    #[error("{command} failed")]
    Prepare {
        command: &'static str,
        #[source]
        source: io::Error,
    },
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error(transparent)]
    Abi(#[from] AbiError),
    #[error("the styling, its images or the presets are unsound:\n  {}", problems.to_string().replace('\n', "\n  "))]
    Unsound { problems: Problems },
    #[error("{action} {}", path.display())]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("serializing the UI model")]
    Serialize(#[source] serde_json::Error),
    #[error("no bundle at {}, run the bundle command first", directory.display())]
    NotBundled { directory: PathBuf },
    #[error(
        "only a device build can be deployed; run it in the device shell, `nix develop .#anagram`"
    )]
    NativeDeploy,
    #[error(
        "--host takes an ssh destination that is not empty and does not start with `-`, not {host:?}"
    )]
    Host { host: String },
    #[error("no connection to {host}: turn the device on, connect it and try `ssh {host}`")]
    Unreachable { host: String },
    #[error("installing on {host} stopped with {status}: its output above says why")]
    NotInstalled { host: String, status: ExitStatus },
    #[error(
        "the bundle at {} no longer matches the plugin ({} missing or changed): bundle it again",
        directory.display(),
        files.join(", ")
    )]
    Stale {
        directory: PathBuf,
        files: Vec<String>,
    },
    #[error("the Turtle files of {} do not follow the ontologies", directory.display())]
    Invalid { directory: PathBuf },
    #[error("the binary at {} is older than its code: bundle it again", binary.display())]
    StaleBinary { binary: PathBuf },
    #[error("the binary at {} is missing: bundle it again", binary.display())]
    MissingBinary { binary: PathBuf },
}

pub fn io_error(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Error {
    move |source| Error::Io {
        action,
        path: path.to_owned(),
        source,
    }
}
