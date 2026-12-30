use std::{env, error::Report, ffi::OsString, iter, process::ExitCode};

use crate::{
    bundle, check, deploy,
    error::Error,
    project::{Project, prepare, prepare_of},
};

#[derive(Clone, Copy)]
enum Builtin {
    Bundle,
    Check,
    Deploy,
}

impl Builtin {
    const ALL: [Self; 3] = [Self::Bundle, Self::Check, Self::Deploy];

    const fn synopsis(self) -> &'static str {
        match self {
            Self::Bundle => "bundle",
            Self::Check => "check",
            Self::Deploy => "deploy [--host <ssh destination>]",
        }
    }

    fn summary(self) -> String {
        match self {
            Self::Bundle => {
                "builds the plugin and assembles the LV2 bundle or the standalone app".to_owned()
            }
            Self::Check => {
                "checks the bundle against the plugin, and a device one against the LV2 tools"
                    .to_owned()
            }
            Self::Deploy => format!(
                "checks the device bundle, installs it on {} or the --host destination and \
                 restarts the plugin services",
                deploy::DEVICE_HOST
            ),
        }
    }
}

/// [`main!`](crate::main!) calls it.
pub fn run<P: Project>() -> ExitCode {
    let arguments = env::args_os()
        .skip(1)
        .map(OsString::into_string)
        .collect::<Result<Vec<_>, _>>();

    match arguments
        .map_err(|_| usage::<P>())
        .and_then(|it| command::<P>(&it))
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xtask: {}", Report::new(error));
            ExitCode::FAILURE
        }
    }
}

/// Writes `main`, and a test that [`problems`](crate::problems) finds nothing.
#[macro_export]
macro_rules! main {
    ($project:ty) => {
        fn main() -> ::std::process::ExitCode {
            $crate::run::<$project>()
        }

        #[cfg(test)]
        #[test]
        fn the_bundle_has_no_problems() {
            let problems = $crate::problems::<$project>();

            ::core::assert!(problems.is_empty(), "{problems}");
        }
    };
}

fn usage<P: Project>() -> Error {
    Error::Usage {
        prepare: prepare_of::<P>().map(|it| it.command),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Command {
    Help,
    Prepare,
    Bundle,
    Check,
    Deploy { host: String },
}

impl Command {
    const fn is_prepared(&self) -> bool {
        matches!(self, Self::Prepare | Self::Bundle)
    }

    fn parse<P: Project>(arguments: &[String]) -> Result<Self, Error> {
        let prepare = prepare_of::<P>().map(|it| it.command);
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();

        match arguments[..] {
            ["help"] => Ok(Self::Help),
            ["bundle"] => Ok(Self::Bundle),
            ["check"] => Ok(Self::Check),
            ["deploy"] => Ok(Self::Deploy {
                host: deploy::DEVICE_HOST.to_owned(),
            }),
            ["deploy", "--host", host] => Ok(Self::Deploy {
                host: deploy::destination(host)?,
            }),
            [name] if Some(name) == prepare => Ok(Self::Prepare),
            [name] => Err(Error::UnknownCommand {
                command: name.to_owned(),
            }),
            _ => Err(usage::<P>()),
        }
    }
}

fn command<P: Project>(arguments: &[String]) -> Result<(), Error> {
    let command = Command::parse::<P>(arguments)?;

    if command.is_prepared() {
        prepare::<P>()?;
    }

    match command {
        Command::Help => {
            println!("{}", help::<P>());
            Ok(())
        }
        Command::Prepare => Ok(()),
        Command::Bundle => bundle::bundle::<P>(),
        Command::Check => check::check::<P>(),
        Command::Deploy { host } => deploy::deploy::<P>(&host),
    }
}

fn help<P: Project>() -> String {
    let prepare = prepare_of::<P>().map(|it| {
        (
            it.command,
            "runs the xtask's own step, also first for bundle".to_owned(),
        )
    });
    let commands = prepare
        .into_iter()
        .chain(Builtin::ALL.map(|it| (it.synopsis(), it.summary())))
        .chain([("help", "lists the commands".to_owned())])
        .collect::<Vec<_>>();
    let width = commands
        .iter()
        .map(|(synopsis, _)| synopsis.len())
        .max()
        .unwrap_or_default();

    iter::once("usage: <command>".to_owned())
        .chain(
            commands
                .iter()
                .map(|(synopsis, summary)| format!("  {synopsis:<width$}  {summary}")),
        )
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, path::Path};

    use rstest::rstest;

    use super::{Command, Error, command, help};
    use crate::{
        fixture::Gain,
        project::{Assets, Prepare, Project},
    };

    thread_local! {
        static PREPARED: Cell<u32> = const { Cell::new(0) };
    }

    struct Drawn;

    impl Drawn {
        const ART: Prepare = Prepare::new("art", |assets| {
            assert_eq!(assets, Path::new("/assets"));
            PREPARED.set(PREPARED.get() + 1);
            Ok(())
        });
    }

    impl Project for Drawn {
        type Plugin = Gain;

        const ASSETS: Option<Assets> = Some(Assets::at_absolute("/assets").with_prepare(Self::ART));
    }

    fn owned(arguments: &[&str]) -> Vec<String> {
        arguments.iter().map(|it| (*it).to_owned()).collect()
    }

    fn deploy(host: &str) -> Command {
        Command::Deploy {
            host: host.to_owned(),
        }
    }

    fn invoke(arguments: &[&str]) -> Result<(), Error> {
        command::<Drawn>(&owned(arguments))
    }

    #[rstest]
    #[case(&["art"], Some(Command::Prepare))]
    #[case(&["help"], Some(Command::Help))]
    #[case(&["bundle"], Some(Command::Bundle))]
    #[case(&["check"], Some(Command::Check))]
    #[case(&["deploy"], Some(deploy("root@192.168.51.1")))]
    #[case(&["deploy", "--host", "root@10.0.0.2"], Some(deploy("root@10.0.0.2")))]
    #[case(&["deploy", "--host"], None)]
    #[case(&["deploy", "--host=root@192.168.51.1"], None)]
    #[case(&["check", "--host", "root@192.168.51.1"], None)]
    #[case(&["--help"], None)]
    fn a_command_line_parses_into_its_command(
        #[case] arguments: &[&str],
        #[case] command: Option<Command>,
    ) {
        assert_eq!(Command::parse::<Drawn>(&owned(arguments)).ok(), command);
    }

    #[rstest]
    #[case::no_destination("")]
    #[case::option("-oProxyCommand=x")]
    fn a_deploy_host_that_ssh_would_take_for_no_destination_or_an_option_is_refused(
        #[case] host: &str,
    ) {
        assert!(matches!(
            Command::parse::<Drawn>(&owned(&["deploy", "--host", host])),
            Err(Error::Host { .. })
        ));
    }

    #[rstest]
    fn an_unknown_command_is_named() {
        assert_eq!(
            invoke(&["bundel"]).unwrap_err().to_string(),
            "unknown command `bundel`; run `help`"
        );
    }

    #[rstest]
    #[case(&Command::Prepare, true)]
    #[case(&Command::Bundle, true)]
    #[case(&Command::Check, false)]
    #[case(&deploy("root@192.168.51.1"), false)]
    fn a_prepare_step_runs_for_its_own_command_and_bundle(
        #[case] command: &Command,
        #[case] prepared: bool,
    ) {
        assert_eq!(command.is_prepared(), prepared);
    }

    #[rstest]
    fn the_prepare_command_runs_its_step_once() {
        PREPARED.set(0);

        assert!(invoke(&["art"]).is_ok());
        assert_eq!(PREPARED.get(), 1);
    }

    #[rstest]
    #[case(&["art", "now"])]
    #[case(&["check", "now"])]
    #[case(&["bundle", "-v"])]
    #[case(&["deploy", "root@192.168.51.1"])]
    #[case(&[])]
    fn a_usage_error_prepares_nothing(#[case] arguments: &[&str]) {
        PREPARED.set(0);

        assert_eq!(
            invoke(arguments).unwrap_err().to_string(),
            "usage: <art|bundle|check|deploy [--host <ssh destination>]|help>"
        );
        assert_eq!(PREPARED.get(), 0);
    }

    #[rstest]
    fn help_lists_every_command_and_prepares_nothing() {
        PREPARED.set(0);

        assert!(invoke(&["help"]).is_ok());
        assert_eq!(PREPARED.get(), 0);
        assert_eq!(
            help::<Drawn>(),
            "usage: <command>
  art                                runs the xtask's own step, also first for bundle
  bundle                             builds the plugin and assembles the LV2 bundle or the standalone app
  check                              checks the bundle against the plugin, and a device one against the LV2 tools
  deploy [--host <ssh destination>]  checks the device bundle, installs it on root@192.168.51.1 or the --host destination and restarts the plugin services
  help                               lists the commands"
        );
    }

    #[rstest]
    fn the_problems_of_a_project_come_after_its_prepare_step() {
        PREPARED.set(0);

        let _ = crate::problems::<Drawn>();

        assert_eq!(PREPARED.get(), 1);
    }
}
