use std::{
    env, fs,
    num::NonZeroU32,
    path::{Path, PathBuf},
    process,
};

use crabgram::Licensing;
use crabgram_styling::{
    Styling,
    ui::{self, Model},
};

use crate::{
    abi,
    assets::asset_file,
    error::{Error, io_error},
    problem::{Problems, ensure_sound},
    project::{Project, asset_directory, controls, info, package},
    standalone,
    tools::{self, ToolError, Workspace, tool},
    turtle,
};

#[derive(Debug)]
pub enum Target {
    Native,
    Device { triple: String },
}

impl Target {
    pub fn current() -> Self {
        tools::device_target().map_or(Self::Native, |triple| Self::Device { triple })
    }

    pub fn binary<P: Project>(&self) -> String {
        match self {
            Self::Native => format!("{}.{}", package::<P>(), env::consts::DLL_EXTENSION),
            Self::Device { .. } => info::<P>().binary(),
        }
    }

    fn extension<P: Project>(&self) -> String {
        Path::new(&self.binary::<P>())
            .extension()
            .map_or_else(String::new, |it| it.to_string_lossy().into_owned())
    }

    fn output_directory<P: Project>(&self, workspace: &Workspace) -> Result<PathBuf, Error> {
        let info = info::<P>();

        Ok(workspace.bundle(&match self {
            Self::Native => info.package().to_owned(),
            Self::Device { .. } => info.bundle(),
        })?)
    }
}

fn create_parent(path: &Path) -> Result<(), Error> {
    path.parent().map_or(Ok(()), |parent| {
        fs::create_dir_all(parent).map_err(io_error("creating", parent))
    })
}

fn write(path: &Path, contents: impl AsRef<[u8]>) -> Result<(), Error> {
    fs::write(path, contents).map_err(io_error("writing", path))
}

pub fn copy(source: &Path, target: &Path) -> Result<(), Error> {
    fs::copy(source, target).map_err(io_error("copying to", target))?;
    Ok(())
}

fn model<P: Project>(styling: &Styling) -> Model {
    let info = info::<P>();

    Model::new(
        info.uri(),
        info.name(),
        NonZeroU32::new(info.channels()).expect("an info has at least one channel"),
        controls::<P>().to_vec(),
        styling.block_settings().cloned().unwrap_or_default(),
    )
}

pub fn assembled<P: Project>(workspace: &Workspace, target: &Target) -> Result<PathBuf, Error> {
    let directory = target.output_directory::<P>(workspace)?;

    if directory.is_dir() {
        Ok(directory)
    } else {
        Err(Error::NotBundled { directory })
    }
}

const DEVICE_RUSTFLAGS: [&str; 5] = [
    "-Ctarget-cpu=cortex-a76",
    "-Znext-solver=coherence",
    "-Zunstable-options",
    "-Cpanic=immediate-abort",
    "-Alinker-messages",
];

fn zigbuild(cargo: &mut process::Command, triple: &str, glibc: &str, licensing: Licensing) {
    cargo
        .env_remove("RUSTFLAGS")
        .env("CARGO_ENCODED_RUSTFLAGS", DEVICE_RUSTFLAGS.join("\x1f"))
        .args(["zigbuild", "--target"])
        .arg(format!("{triple}.{glibc}"))
        .args(["-Z", "build-std=std,panic_abort"]);

    if licensing.checks() {
        cargo.args(["--features", "crabgram/licensing"]);
    }
}

pub fn build<P: Project>(workspace: &Workspace, target: &Target) -> Result<PathBuf, ToolError> {
    let package_id = workspace.package_id(package::<P>())?;
    let mut command = process::Command::new(tools::cargo()?);

    match target {
        Target::Native => {
            command.arg("build");
        }
        Target::Device { triple } => zigbuild(
            &mut command,
            triple,
            &abi::device_glibc()?,
            info::<P>().licensing(),
        ),
    }

    tools::build_cdylib(
        command
            .current_dir(&workspace.root)
            .args(["--release", "--package", &package_id.repr]),
        package_id,
        &target.extension::<P>(),
    )
}

fn recreate(directory: PathBuf) -> Result<PathBuf, Error> {
    if directory.exists() {
        fs::remove_dir_all(&directory).map_err(io_error("removing", &directory))?;
    }

    fs::create_dir_all(&directory).map_err(io_error("creating", &directory))?;
    Ok(directory)
}

fn install_binary<P: Project>(
    artifact: &Path,
    directory: &Path,
    target: &Target,
) -> Result<(), Error> {
    let binary = directory.join(target.binary::<P>());

    copy(artifact, &binary)?;

    if let Target::Device { .. } = target {
        tools::run(
            process::Command::new(tool("PATCHELF_TOOL")?)
                .arg("--remove-rpath")
                .args(["--remove-needed", "libgcc_s.so.1"])
                .arg(&binary),
        )?;
    }

    Ok(())
}

fn named_images<P: Project>(styling: &Styling) -> Result<Vec<(String, Vec<u8>)>, Error> {
    styling
        .images(controls::<P>())
        .into_keys()
        .map(|path| {
            let source =
                asset_file(asset_directory::<P>(), path).map_err(|problem| Error::Unsound {
                    problems: Problems::from_iter([problem]),
                })?;
            let contents = fs::read(&source).map_err(io_error("reading", &source))?;

            Ok((path.to_owned(), contents))
        })
        .collect()
}

pub fn descriptions<P: Project>(
    styling: &Styling,
    target: &Target,
) -> Result<Vec<(String, Vec<u8>)>, Error> {
    match target {
        Target::Native => {
            let mut json = Vec::new();

            model::<P>(styling)
                .write(&mut json)
                .map_err(Error::Serialize)?;
            Ok(vec![(ui::FILE.to_owned(), json)])
        }
        Target::Device { .. } => Ok(turtle::files::<P::Plugin>(styling, &P::presets())
            .into_iter()
            .map(|(name, text)| (name, text.into_bytes()))
            .collect()),
    }
}

pub fn files<P: Project>(
    styling: &Styling,
    target: &Target,
) -> Result<Vec<(String, Vec<u8>)>, Error> {
    Ok([
        descriptions::<P>(styling, target)?,
        named_images::<P>(styling)?,
    ]
    .concat())
}

pub fn write_files<P: Project>(
    styling: &Styling,
    directory: &Path,
    target: &Target,
) -> Result<(), Error> {
    files::<P>(styling, target)?
        .iter()
        .try_for_each(|(name, contents)| {
            let path = directory.join(name);

            create_parent(&path)?;
            write(&path, contents)
        })
}

fn assemble<P: Project>(
    workspace: &Workspace,
    styling: &Styling,
    artifact: &Path,
    directory: &Path,
    target: &Target,
) -> Result<(), Error> {
    install_binary::<P>(artifact, directory, target)?;
    write_files::<P>(styling, directory, target)?;

    match target {
        Target::Native => standalone::install::<P>(workspace, directory),
        Target::Device { .. } => Ok(()),
    }
}

pub fn bundle<P: Project>() -> Result<(), Error> {
    let styling = P::styling();

    ensure_sound::<P>(&styling)?;

    let workspace = Workspace::load()?;
    let target = Target::current();
    let directory = target.output_directory::<P>(&workspace)?;
    let artifact = build::<P>(&workspace, &target)?;
    let directory = recreate(directory)?;

    assemble::<P>(&workspace, &styling, &artifact, &directory, &target).inspect_err(|_| {
        if let Err(cleanup) = fs::remove_dir_all(&directory) {
            eprintln!(
                "xtask: removing the failed bundle {} failed too: {cleanup}",
                directory.display()
            );
        }
    })?;
    println!("bundled {}", directory.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use crabgram::Licensing;
    use rstest::rstest;

    use super::{Target, info, recreate, zigbuild};
    use crate::{fixture::Xtask, tools::line};

    #[rstest]
    #[case::off(Licensing::Off, "")]
    #[case::free(Licensing::Free, " --features crabgram/licensing")]
    #[case::commercial(Licensing::Commercial, " --features crabgram/licensing")]
    fn a_device_build_pins_the_glibc_and_links_the_license_check_the_plugin_asks_for(
        #[case] licensing: Licensing,
        #[case] features: &str,
    ) {
        let mut cargo = process::Command::new("cargo");

        zigbuild(&mut cargo, "aarch64-unknown-linux-gnu", "2.34", licensing);

        assert_eq!(
            line(&cargo),
            format!(
                "cargo zigbuild --target aarch64-unknown-linux-gnu.2.34 \
                 -Z build-std=std,panic_abort{features}"
            )
        );
    }

    #[rstest]
    fn a_recreated_directory_keeps_nothing_of_the_last_bundle() {
        let root = env::temp_dir().join(format!("crabgram-recreate-{}", process::id()));
        let directory = root.join("gain.lv2");
        let entries = || fs::read_dir(&directory).unwrap().count();

        recreate(directory.clone()).unwrap();
        fs::create_dir(directory.join("asset")).unwrap();
        fs::write(directory.join("asset/old.png"), "").unwrap();

        let before = entries();

        recreate(directory.clone()).unwrap();

        let after = entries();

        fs::remove_dir_all(&root).unwrap();
        assert_eq!((before, after), (1, 0));
    }

    #[rstest]
    fn the_device_binary_is_the_one_the_description_names_with_the_extension_cargo_builds() {
        let device = Target::Device {
            triple: "aarch64-unknown-linux-gnu".to_owned(),
        };

        assert_eq!(device.binary::<Xtask>(), info::<Xtask>().binary());
        assert_eq!(device.extension::<Xtask>(), "so");
        assert_eq!(
            Target::Native.extension::<Xtask>(),
            std::env::consts::DLL_EXTENSION
        );
    }
}
