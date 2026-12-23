//! The commands of the xtask: parsing a command line, and running it after the step it needs.

use std::{env, error::Report, ffi::OsString, iter, process::ExitCode};

use crate::{
    bundle, check, deploy,
    error::Error,
    project::{Prepare, Project, prepare, prepare_of},
};

/// A command [`run`] gives every xtask.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Builtin {
    /// `bundle`.
    Bundle,
    /// `check`.
    Check,
    /// `deploy`.
    Deploy,
}

impl Builtin {
    const ALL: [Self; 3] = [Self::Bundle, Self::Check, Self::Deploy];

    /// The name that runs it.
    const fn name(self) -> &'static str {
        match self {
            Self::Bundle => "bundle",
            Self::Check => "check",
            Self::Deploy => "deploy",
        }
    }

    const fn synopsis(self) -> &'static str {
        match self {
            Self::Bundle | Self::Check => self.name(),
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

/// Runs the command named by the arguments, after the [`Prepare`] step it needs.
///
/// Prints any error and returns failure; `help` lists the commands.
///
/// ```no_run
/// # struct Xtask;
/// # impl crabgram_build::Project for Xtask { type Plugin = Gain; }
/// # use crabgram::{Context, Controls, Info, Plugin};
/// # #[derive(Controls)] pub struct Params { gain: f32 }
/// # pub struct Gain;
/// # impl Plugin for Gain {
/// #     type Controls = Params;
/// #     const INFO: Info = crabgram::info! {
/// #         uri: c"urn:example:gain",
/// #         name: "Example Gain",
/// #         description: "Gain.",
/// #         abbreviation: "GN",
/// #         category: Utility,
/// #         channels: 1,
/// #     };
/// #     fn new() -> Self { Self }
/// #     fn run(&mut self, _: &Params, _: &mut Context<'_, Self>) {}
/// # }
/// fn main() -> std::process::ExitCode {
///     crabgram_build::run::<Xtask>()
/// }
/// ```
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

fn usage<P: Project>() -> Error {
    Error::Usage {
        prepare: prepare_of::<P>().map(|it| it.command),
    }
}

/// A command of the xtask.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Command {
    Help,
    Prepare,
    Bundle,
    Check,
    Deploy { host: String },
}

impl Command {
    /// Whether `prepare` runs first: for its own command and those it runs before.
    fn prepared_by(&self, prepare: &Prepare) -> bool {
        let before = |builtin| prepare.before.contains(&builtin);

        match self {
            Self::Help => false,
            Self::Prepare => true,
            Self::Bundle => before(Builtin::Bundle),
            Self::Check => before(Builtin::Check),
            Self::Deploy { .. } => before(Builtin::Deploy),
        }
    }

    /// The command of a command line, parsed before anything runs.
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
            [name] if !Self::known(name, prepare) => Err(Error::UnknownCommand {
                command: name.to_owned(),
            }),
            _ => Err(usage::<P>()),
        }
    }

    fn known(name: &str, prepare: Option<&str>) -> bool {
        Builtin::ALL.iter().any(|it| it.name() == name) || name == "help" || Some(name) == prepare
    }
}

fn command<P: Project>(arguments: &[String]) -> Result<(), Error> {
    let command = Command::parse::<P>(arguments)?;

    if prepare_of::<P>().is_some_and(|it| command.prepared_by(&it)) {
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

/// One line per command: its synopsis, then what it does.
fn help<P: Project>() -> String {
    let prepare = prepare_of::<P>().map(|it| {
        let before = it
            .before
            .iter()
            .map(|builtin| builtin.name())
            .collect::<Vec<_>>()
            .join(", ");

        (
            it.command,
            if before.is_empty() {
                "runs the xtask's own step".to_owned()
            } else {
                format!("runs the xtask's own step, also first for {before}")
            },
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

    use super::{Builtin, Command, Error, command, help};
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
    #[case::by_default(Drawn::ART, [true, true, false, false])]
    #[case::before_check_too(
        Drawn::ART.with_before(&[Builtin::Bundle, Builtin::Check]),
        [true, true, true, false]
    )]
    fn a_prepare_step_runs_for_its_own_command_and_those_it_runs_before(
        #[case] prepare: Prepare,
        #[case] prepared: [bool; 4],
    ) {
        let commands = [
            Command::Prepare,
            Command::Bundle,
            Command::Check,
            deploy("root@192.168.51.1"),
        ];

        assert_eq!(commands.map(|it| it.prepared_by(&prepare)), prepared);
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
    #[should_panic(expected = "must run before bundle too")]
    fn a_prepare_step_before_check_but_not_bundle_is_refused() {
        let _ = Drawn::ART.with_before(&[Builtin::Check]);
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
