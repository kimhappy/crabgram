use std::{
    collections::HashSet,
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

use crabgram_styling::{PathReason, Problem};

use crate::{ASSET_DIRECTORY, BundleProblem};

fn in_asset_directory(path: &str) -> Option<&Path> {
    Path::new(path).strip_prefix(ASSET_DIRECTORY).ok()
}

pub fn asset_file(assets: Option<&Path>, path: &str) -> Result<PathBuf, BundleProblem> {
    let assets = assets.ok_or_else(|| BundleProblem::NoAssetDirectory {
        path: path.to_owned(),
    })?;

    if let Some(reason) = PathReason::of(path) {
        return Err(Problem::PathInvalid {
            path: path.to_owned(),
            reason,
        }
        .into());
    }

    let relative =
        in_asset_directory(path).ok_or_else(|| BundleProblem::OutsideAssetDirectory {
            path: path.to_owned(),
        })?;

    if relative.as_os_str().is_empty() {
        return Err(BundleProblem::NamesAssetDirectory {
            path: path.to_owned(),
        });
    }

    Ok(assets.join(relative))
}

fn write_asset(directory: &Path, path: &str, bytes: &[u8]) -> io::Result<()> {
    let file = asset_file(Some(directory), path)
        .map_err(|problem| io::Error::new(io::ErrorKind::InvalidInput, problem))?;

    if fs::read(&file).is_ok_and(|it| it == bytes) {
        return Ok(());
    }

    fs::create_dir_all(file.parent().unwrap_or(directory))?;
    fs::write(file, bytes)
}

/// Writes each `asset/<file>` to `<directory>/<file>`. An unchanged file keeps its age.
///
/// # Errors
///
/// If a path names no file below `asset/`, or a file cannot be written.
pub fn write_assets<Name: AsRef<str>, Image>(
    directory: &Path,
    images: impl IntoIterator<Item = (Name, Image)>,
    encode: impl Fn(&Image) -> Vec<u8>,
) -> io::Result<()> {
    images
        .into_iter()
        .try_for_each(|(path, image)| write_asset(directory, path.as_ref(), &encode(&image)))
}

fn hidden(path: &Path) -> bool {
    path.file_name()
        .map(OsStr::as_encoded_bytes)
        .is_some_and(|it| it.starts_with(b"."))
}

fn files(directory: &Path) -> Result<Vec<PathBuf>, BundleProblem> {
    let unreadable = |error: std::io::Error| BundleProblem::AssetDirectoryUnreadable {
        directory: directory.to_owned(),
        error: error.to_string(),
    };

    fs::read_dir(directory)
        .map_err(unreadable)?
        .map(|entry| {
            let entry = entry.map_err(unreadable)?;
            let path = entry.path();
            let kind = entry.file_type().map_err(unreadable)?;

            if hidden(&path) || (kind.is_symlink() && path.is_dir()) {
                Ok(Vec::new())
            } else if kind.is_dir() {
                files(&path)
            } else {
                Ok(vec![path])
            }
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|it| it.concat())
}

pub fn unnamed<'a>(
    assets: Option<&Path>,
    paths: impl IntoIterator<Item = &'a str>,
) -> Vec<BundleProblem> {
    let Some(directory) = assets else {
        return Vec::new();
    };
    let named: HashSet<PathBuf> = paths
        .into_iter()
        .filter_map(|path| Some(directory.join(in_asset_directory(path)?)))
        .collect();

    match files(directory) {
        Err(problem) => vec![problem],
        Ok(files) => files
            .into_iter()
            .filter(|file| !named.contains(file))
            .map(|file| BundleProblem::UnnamedAsset {
                file: Path::new(ASSET_DIRECTORY)
                    .join(file.strip_prefix(directory).unwrap_or(&file)),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use crabgram_styling::Problem;
    use rstest::rstest;

    use super::{asset_file, unnamed, write_asset, write_assets};
    use crate::BundleProblem;

    #[rstest]
    fn a_styling_path_names_a_file_of_the_asset_directory() {
        assert_eq!(
            asset_file(Some(Path::new("/assets")), "asset/knob/big.png").unwrap(),
            Path::new("/assets/knob/big.png")
        );
        assert!(matches!(
            asset_file(Some(Path::new("/assets")), "image/knob.png"),
            Err(BundleProblem::OutsideAssetDirectory { ref path }) if path == "image/knob.png"
        ));
        assert!(matches!(
            asset_file(Some(Path::new("/assets")), "asset"),
            Err(BundleProblem::NamesAssetDirectory { ref path }) if path == "asset"
        ));
        assert!(matches!(
            asset_file(Some(Path::new("/assets")), "asset/"),
            Err(BundleProblem::Styling(Problem::PathInvalid { ref path, .. })) if path == "asset/"
        ));
        assert!(matches!(
            asset_file(None, "asset/knob.png"),
            Err(BundleProblem::NoAssetDirectory { ref path }) if path == "asset/knob.png"
        ));
    }

    #[rstest]
    fn an_asset_path_that_leaves_the_directory_is_refused_before_writing() {
        let assets = std::env::temp_dir().join(format!("crabgram-escape-{}", std::process::id()));
        let escaped = write_asset(&assets, "asset/../escaped.png", b"png").unwrap_err();

        assert_eq!(escaped.kind(), std::io::ErrorKind::InvalidInput);
        assert_eq!(
            escaped.to_string(),
            r#""asset/../escaped.png" leaves the bundle"#
        );
        assert!(!assets.exists());
        assert!(!std::env::temp_dir().join("escaped.png").exists());
    }

    #[rstest]
    fn every_image_is_encoded_and_written() {
        let assets = std::env::temp_dir().join(format!("crabgram-images-{}", std::process::id()));
        let images = [("asset/a.png", 1_u8), ("asset/b/c.png", 2)];

        write_assets(&assets, images, |image| vec![*image]).unwrap();

        let written = ["a.png", "b/c.png"].map(|file| fs::read(assets.join(file)).unwrap());

        fs::remove_dir_all(&assets).unwrap();
        assert_eq!(written, [[1], [2]]);
    }

    #[rstest]
    fn an_asset_is_written_only_when_its_contents_change() {
        let assets = std::env::temp_dir().join(format!("crabgram-written-{}", std::process::id()));
        let file = assets.join("knob/big.png");
        let age = || fs::metadata(&file).and_then(|it| it.modified()).unwrap();

        write_asset(&assets, "asset/knob/big.png", b"old").unwrap();
        fs::File::options()
            .write(true)
            .open(&file)
            .and_then(|it| it.set_modified(std::time::UNIX_EPOCH))
            .unwrap();
        write_asset(&assets, "asset/knob/big.png", b"old").unwrap();

        let kept = age();

        write_asset(&assets, "asset/knob/big.png", b"new").unwrap();

        let contents = fs::read(&file).unwrap();
        let rewritten = age();
        let outside = write_asset(&assets, "image/knob.png", b"").unwrap_err();

        fs::remove_dir_all(&assets).unwrap();
        assert_eq!(kept, std::time::UNIX_EPOCH);
        assert_ne!(rewritten, std::time::UNIX_EPOCH);
        assert_eq!(contents, b"new");
        assert_eq!(outside.kind(), std::io::ErrorKind::InvalidInput);
        assert_eq!(
            outside.to_string(),
            r#""image/knob.png" lies outside asset/, the only directory of images the bundle ships"#
        );
    }

    #[rstest]
    fn files_the_styling_never_names_are_reported() {
        let assets = std::env::temp_dir().join(format!("crabgram-unnamed-{}", std::process::id()));

        fs::create_dir_all(assets.join("knob")).unwrap();
        for file in ["knob.png", "knob/unused.png", ".hidden.png"] {
            fs::write(assets.join(file), b"").unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(assets.join("knob"), assets.join("linked")).unwrap();

        let found: Vec<String> = unnamed(Some(&assets), ["asset/knob.png"])
            .iter()
            .map(ToString::to_string)
            .collect();

        fs::remove_dir_all(&assets).unwrap();
        assert_eq!(
            found,
            ["asset/knob/unused.png is in the asset directory, but the styling never names it"]
        );
        assert_eq!(unnamed(None, []), []);
    }
}
