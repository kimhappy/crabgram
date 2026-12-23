//! Installs the bundle on a host over one SSH connection.

use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{
    bundle::Target,
    check,
    error::{Error, io_error},
    project::{Project, info},
    tools::{self, ToolError, Workspace},
    turtle::MANIFEST,
};

pub const DEVICE_HOST: &str = "root@192.168.51.1";
const DEVICE_LV2_DIRECTORY: &str = "/root/.lv2";
/// Restarted after the install.
const DEVICE_SERVICES: [&str; 2] = ["jack2", "lvgl-app"];
const SSH: &str = "ssh";
/// The exit status of ssh itself; any other is that of the command it ran.
const SSH_DISCONNECTED: i32 = 255;
/// Without it, a device that is off keeps ssh waiting for minutes.
const CONNECT_TIMEOUT: &str = "ConnectTimeout=10";

/// `host`, unless ssh would take it for no destination or for an option.
pub fn destination(host: &str) -> Result<String, Error> {
    if host.is_empty() || host.starts_with('-') {
        Err(Error::Host {
            host: host.to_owned(),
        })
    } else {
        Ok(host.to_owned())
    }
}

pub fn deploy<P: Project>(host: &str) -> Result<(), Error> {
    let target @ Target::Device { .. } = Target::current() else {
        return Err(Error::NativeDeploy);
    };
    let directory = check::checked::<P>(&Workspace::load()?, &target)?;
    let [archive, install] = commands(
        host,
        &directory,
        &members(&directory).map_err(io_error("reading", &directory))?,
        &info::<P>().bundle(),
    );

    tools::pipe(archive, install).map_err(|error| undeployed(host, error))?;
    println!("deployed {} to {host}", directory.display());
    Ok(())
}

/// What a failed deploy to `host` tells the user, without the script ssh was given.
fn undeployed(host: &str, error: ToolError) -> Error {
    match error {
        ToolError::Failed { line, status } if line.starts_with(SSH) => {
            let host = host.to_owned();

            if status.code() == Some(SSH_DISCONNECTED) {
                Error::Unreachable { host }
            } else {
                Error::NotInstalled { host, status }
            }
        }
        other => other.into(),
    }
}

/// `text` as one word of the shell.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// What the archive holds of the bundle at `directory`: the manifest last, so that an archive cut
/// short lacks it.
fn members(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut names = fs::read_dir(directory)?
        .map(|entry| Ok(entry?.file_name()))
        .collect::<io::Result<Vec<OsString>>>()?;

    names.sort_by_cached_key(|name| (name == MANIFEST, name.clone()));
    Ok(names
        .into_iter()
        .map(|name| Path::new(".").join(name))
        .collect())
}

/// Unpacks the archive on its input beside the bundle installed in `lv2`, swaps the two once the
/// manifest is there, and restarts [`DEVICE_SERVICES`]. A bundle that an interrupted swap left
/// aside goes back first.
fn script(lv2: &str, bundle: &str) -> String {
    let bundle = format!("{lv2}/{bundle}");
    let lv2 = quoted(lv2);
    let installed = quoted(&bundle);
    let staged = quoted(&format!("{bundle}.staged"));
    let manifest = quoted(&format!("{bundle}.staged/{MANIFEST}"));
    let old = quoted(&format!("{bundle}.old"));

    [
        "set -e".to_owned(),
        format!("mkdir -p {lv2}"),
        format!("if [ -e {old} ] && [ ! -e {installed} ]; then mv {old} {installed}; fi"),
        format!("rm -rf {staged} {old}"),
        format!("mkdir {staged}"),
        format!("tar -x -o -f - -C {staged}"),
        format!("test -e {manifest}"),
        format!("if [ -e {installed} ]; then mv {installed} {old}; fi"),
        format!("mv {staged} {installed}"),
        format!("rm -rf {old}"),
        format!("systemctl restart {}", DEVICE_SERVICES.join(" ")),
    ]
    .join("; ")
}

/// The archive of the `members` of the bundle at `directory`, and the SSH command that installs it on `host`.
fn commands(host: &str, directory: &Path, members: &[PathBuf], bundle: &str) -> [Command; 2] {
    let mut archive = Command::new("tar");
    let mut install = Command::new(SSH);

    archive
        .env("COPYFILE_DISABLE", "1")
        .arg("-C")
        .arg(directory)
        .args(["-c", "-f", "-"])
        .args(members);
    install
        .args(["-o", CONNECT_TIMEOUT, "--", host])
        .arg(format!(
            "sh -c {}",
            quoted(&script(DEVICE_LV2_DIRECTORY, bundle))
        ));
    [archive, install]
}

#[cfg(test)]
mod tests {
    use std::{
        env, fs,
        path::{Path, PathBuf},
        process::{self, Command},
    };

    use rstest::rstest;

    use super::{MANIFEST, commands, members, quoted, script, undeployed};
    use crate::tools::{self, ToolError, line};

    #[rstest]
    fn a_deploy_unpacks_the_bundle_beside_the_installed_one_swaps_them_and_restarts_the_services() {
        assert_eq!(
            script("/root/.lv2", "gain.lv2"),
            "set -e; mkdir -p '/root/.lv2'; \
             if [ -e '/root/.lv2/gain.lv2.old' ] && [ ! -e '/root/.lv2/gain.lv2' ]; \
             then mv '/root/.lv2/gain.lv2.old' '/root/.lv2/gain.lv2'; fi; \
             rm -rf '/root/.lv2/gain.lv2.staged' '/root/.lv2/gain.lv2.old'; \
             mkdir '/root/.lv2/gain.lv2.staged'; tar -x -o -f - -C '/root/.lv2/gain.lv2.staged'; \
             test -e '/root/.lv2/gain.lv2.staged/manifest.ttl'; \
             if [ -e '/root/.lv2/gain.lv2' ]; then mv '/root/.lv2/gain.lv2' '/root/.lv2/gain.lv2.old'; fi; \
             mv '/root/.lv2/gain.lv2.staged' '/root/.lv2/gain.lv2'; rm -rf '/root/.lv2/gain.lv2.old'; \
             systemctl restart jack2 lvgl-app"
        );
    }

    #[rstest]
    #[case::unreachable(
        "ssh",
        "exit 255",
        "no connection to root@10.0.0.2: turn the device on, connect it and try \
         `ssh root@10.0.0.2`"
    )]
    #[case::refused(
        "ssh",
        "exit 5",
        "installing on root@10.0.0.2 stopped with exit status: 5: its output above says why"
    )]
    #[case::no_archive("tar", "exit 2", "tar -c exit 2 exited with exit status: 2")]
    fn a_failed_deploy_says_what_to_do_without_the_script(
        #[case] program: &str,
        #[case] script: &str,
        #[case] message: &str,
    ) {
        let status = Command::new("sh").args(["-c", script]).status().unwrap();
        let failed = ToolError::Failed {
            line: format!("{program} -c {script}"),
            status,
        };

        assert_eq!(undeployed("root@10.0.0.2", failed).to_string(), message);
    }

    /// Puts `files` in the bundle directory `name` of `lv2`, each holding `contents`.
    fn write_bundle(lv2: &Path, name: &str, files: &[&str], contents: &str) {
        fs::create_dir_all(lv2.join(name)).unwrap();
        for file in files {
            fs::write(lv2.join(name).join(file), contents).unwrap();
        }
    }

    #[cfg(unix)]
    #[rstest]
    #[case::first_install(&[], true, "new")]
    #[case::replaced(&["gain.lv2"], true, "new")]
    #[case::replaced_after_an_interrupted_swap(&["gain.lv2.old"], true, "new")]
    #[case::cut_short(&["gain.lv2"], false, "old")]
    #[case::cut_short_after_an_interrupted_swap(&["gain.lv2.old"], false, "old")]
    fn the_device_keeps_a_whole_bundle_whatever_the_deploy_meets(
        #[case] present: &[&str],
        #[case] complete: bool,
        #[case] installed: &str,
        #[values("plain", "it's spaced")] directory: &str,
    ) {
        let root = env::temp_dir().join(format!(
            "crabgram-deploy-{}-{complete}-{}-{}",
            process::id(),
            present.join("-"),
            directory.len()
        ));
        let (source, lv2) = (root.join("source"), root.join(directory));
        let files: &[&str] = if complete {
            &["gain.so", MANIFEST]
        } else {
            &["gain.so"]
        };

        write_bundle(&source, "gain.lv2", files, "new");
        for name in present {
            write_bundle(&lv2, name, &["gain.so", MANIFEST], "old");
        }

        let bundle = source.join("gain.lv2");
        let [archive, _] = commands("host", &bundle, &members(&bundle).unwrap(), "gain.lv2");
        let mut install = Command::new("sh");

        install.arg("-c").arg(format!(
            "systemctl() {{ :; }}; {}",
            script(lv2.to_str().unwrap(), "gain.lv2")
        ));

        let deployed = tools::pipe(archive, install);
        let left = fs::read_dir(&lv2)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .filter(|name| name != "gain.lv2.staged")
            .collect::<Vec<_>>();
        let read =
            ["gain.so", MANIFEST].map(|file| fs::read_to_string(lv2.join("gain.lv2").join(file)));

        fs::remove_dir_all(&root).unwrap();
        assert_eq!(deployed.is_ok(), complete);
        assert_eq!(left, ["gain.lv2"]);
        assert_eq!(read.map(Result::unwrap), [installed; 2]);
    }

    #[rstest]
    fn the_manifest_goes_last() {
        let bundle = env::temp_dir().join(format!("crabgram-members-{}.lv2", process::id()));

        fs::create_dir_all(bundle.join("asset")).unwrap();
        for name in ["manifest.ttl", "gain.so", "ports.ttl"] {
            fs::write(bundle.join(name), name).unwrap();
        }

        let members = members(&bundle).unwrap();

        fs::remove_dir_all(&bundle).unwrap();
        assert_eq!(
            members,
            ["./asset", "./gain.so", "./ports.ttl", "./manifest.ttl"].map(PathBuf::from)
        );
    }

    #[rstest]
    fn the_bundle_goes_over_one_connection_as_an_archive() {
        let [archive, install] = commands(
            "root@192.168.51.1",
            Path::new("/build/gain.lv2"),
            &["./gain.so", "./manifest.ttl"].map(PathBuf::from),
            "gain.lv2",
        );
        let lines = [&archive, &install].map(line);

        assert_eq!(
            archive.get_envs().collect::<Vec<_>>(),
            [("COPYFILE_DISABLE".as_ref(), Some("1".as_ref()))],
            "the archive holds no macOS metadata entries"
        );

        assert_eq!(
            lines,
            [
                "tar -C /build/gain.lv2 -c -f - ./gain.so ./manifest.ttl".to_owned(),
                format!(
                    "ssh -o ConnectTimeout=10 -- root@192.168.51.1 sh -c {}",
                    quoted(&script("/root/.lv2", "gain.lv2"))
                ),
            ]
        );
        assert_eq!(quoted("it's"), r"'it'\''s'");
    }
}
