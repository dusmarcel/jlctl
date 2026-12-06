use std::{fs::create_dir_all, path::Path};

use anyhow::{Result, bail};
use clap::{ArgMatches, Command, arg, command, error::ErrorKind, parser::ValueSource, value_parser};
use directories::ProjectDirs;

mod action;
use action::{
    Action,
    ProfilesAction,
    CasesAction
};
mod profile;
use profile::{
    Overrides,
    Profile,
    create_profile,
    delete_profile,
    load_profiles,
    save_profiles,
    select_profile,
    update_profile,
};

use jl::JLC;

fn build_cli() -> Command {
    command!()
        .subcommand_required(true)
        .arg_required_else_help(true)
        .arg(
            arg!(-u --user <USER> "Username for authentication")
                .global(true)
        )
        .arg(
            arg!(-p --password <PASSWORD> "Password for authentication")
                .global(true)
        )
        .arg(
            arg!(-H --host <HOST> "Host of the j-lawyer-server")
                .global(true)
        )
        .arg(
            arg!(-P --port <PORT> "Port of the j-lawyer-server")
                .value_parser(value_parser!(u16))
                .global(true)
        )
        .arg(
            arg!(-s --ssl "Use SSL for the connection (https instead of http)")
                .conflicts_with("nossl")
                .global(true)
        )
        .arg(
            arg!(--nossl "Don't use SSL for the connection (http instead of https)")
                .conflicts_with("ssl")
                .global(true)
        )
        .arg(
            arg!(profile: -Q --profile <PROFILE> "id or name of the profile to use")
                .conflicts_with("profilename")
                .conflicts_with("profileid")
                .global(true)
        )
        .arg(
            arg!(profilename: -N --profilename <PROFILE_NAME> "Name of the profile to use")
                .conflicts_with("profile")
                .conflicts_with("profileid")
                .global(true)
        )
        .arg(
            arg!(profileid: -I --profileid <PROFILE_ID> "ID of the profile to use")
                .value_parser(value_parser!(u16))
                .conflicts_with("profile")
                .conflicts_with("profilename")
                .global(true)
        )
        .subcommand(
            command!("profiles")
                .about("Manage profiles for the connection to the j-lawyer server")
                .subcommand_required(true)
                .arg_required_else_help(true)
                .subcommand(
                    command!("create")
                        .about("Create and save a new profile")
                        .arg(
                            arg!(-n --name <NAME> "Name of the profile to save (optional)")
                        )
                        .arg(
                            arg!(-d --default "Set the profile as default")
                        )
                        .arg (
                            arg!(-S --savepassword "Save the password in the profile")
                        )
                )
                .subcommand(
                    command!("list")
                        .about("List all saved profiles")
                )
                .subcommand(
                    command!("current")
                        .about("Show the current profile")
                )
                .subcommand(
                    command!("update")
                        .about("Update an existing profile")
                        .arg(
                            arg!(-n --name <NAME> "New name of the profile")
                        )
                        .arg(
                            arg!(-d --default "Set the profile as default")
                        )
                        .arg (
                            arg!(-S --savepassword "Save the password given with -p/--password in the profile")
                                .conflicts_with("deletepassword")
                        )
                        .arg (
                            arg!(deletepassword: -D --deletepassword "Delete the password from the profile")
                                .conflicts_with("savepassword")
                        )
                )
                .subcommand(
                    command!("delete")
                        .about("Delete an existing profile")
                )
        )
        .subcommand(
            command!("cases")
            .about("Manage j-lawyer cases")
            .subcommand_required(true)
            .arg_required_else_help(true)
            .subcommand(
                command!("list")
                    .about("List all cases")
            )
        )
}

/// Parses the command line like `Command::try_get_matches_from`, but also
/// rejects conflicting global options given at different positions.
fn parse_args<I, T>(args: I) -> Result<ArgMatches, clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let matches = build_cli().try_get_matches_from(args)?;
    check_global_conflicts(&matches)?;
    Ok(matches)
}

/// clap checks conflicts only within one subcommand level, so conflicting
/// global options split across levels (e.g. `-s cases list --nossl`) are not
/// detected by clap itself. Their values are merged into the top-level
/// matches, so check the conflicts there.
fn check_global_conflicts(matches: &ArgMatches) -> Result<(), clap::Error> {
    const CONFLICTS: [(&str, &str); 4] = [
        ("ssl", "nossl"),
        ("profile", "profilename"),
        ("profile", "profileid"),
        ("profilename", "profileid"),
    ];
    let given = |id: &str| matches.value_source(id) == Some(ValueSource::CommandLine);
    for (a, b) in CONFLICTS {
        if given(a) && given(b) {
            return Err(build_cli().error(
                ErrorKind::ArgumentConflict,
                format!("the argument '--{a}' cannot be used with '--{b}'"),
            ));
        }
    }
    Ok(())
}

fn parse_action(matches: &ArgMatches) -> Action {
    match matches.subcommand() {
        Some(("profiles", matches)) => {
            match matches.subcommand() {
                Some(("create", matches)) => {
                    let name = matches.get_one::<String>("name");
                    let default = matches.get_flag("default");
                    let savepassword = matches.get_flag("savepassword");
                    Action::Profiles(ProfilesAction::Create { name: name.cloned(), default, savepassword })
                }
                Some(("list", _)) => {
                    Action::Profiles(ProfilesAction::List)
                }
                Some(("current", _)) => {
                    Action::Profiles(ProfilesAction::Current)
                }
                Some(("update", matches)) => {
                    let name = matches.get_one::<String>("name");
                    let default = matches.get_flag("default");
                    let savepassword = matches.get_flag("savepassword");
                    let deletepassword = matches.get_flag("deletepassword");
                    Action::Profiles(ProfilesAction::Update { name: name.cloned(), default, savepassword, deletepassword })
                }
                Some(("delete", _)) => {
                    Action::Profiles(ProfilesAction::Delete)
                }
                _ => {
                    unreachable!("Invalid subcommand! Type 'jlctl profiles help' for usage information.");
                }
            }
        }
        Some(("cases", matches)) => {
            match matches.subcommand() {
                Some(("list", _)) => {
                    Action::Cases(CasesAction::List)
                }
                _ => {
                    unreachable!("Invalid subcommand! Type 'jlctl cases help' for usage information.");
                }
            }
        }
        _ => {
            unreachable!("Invalid subcommand! Type 'jlctl help' for usage information.");
        }
    }
}

/// Saves the profiles to `profiles.json` in the configuration directory.
fn store(conf_dir: Option<&Path>, profiles: &[Profile]) -> Result<()> {
    if let Some(conf_dir) = conf_dir {
        create_dir_all(conf_dir)?;
        let path = conf_dir.join("profiles.json");
        if let Some(path) = path.to_str() {
            save_profiles(path, profiles)?;
        } else {
            eprintln!("Error: Couldn't determine configuration directory. Profiles will not be saved!");
        }
    }
    Ok(())
}

/// Prints all saved profiles with their IDs.
fn print_profiles(profiles: &[Profile]) {
    println!("Currently available profiles:");
    println!("================================================================");
    if profiles.is_empty() {
        println!("No profiles found!");
        println!("================================================================");
    }
    for (id, profile) in profiles.iter().enumerate() {
        println!("ID:       {}", id);
        println!("{}", profile);
        println!("================================================================");
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let matches = parse_args(std::env::args_os()).unwrap_or_else(|e| e.exit());
    let user = matches.get_one::<String>("user");
    let password = matches.get_one::<String>("password");
    let host = matches.get_one::<String>("host");
    let port = matches.get_one::<u16>("port");
    let ssl = matches.get_flag("ssl");
    let nossl = matches.get_flag("nossl");
    let profile_param = matches.get_one::<String>("profile");
    let profile_name = matches.get_one::<String>("profilename");
    let profile_id = matches.get_one::<u16>("profileid");

    let action = parse_action(&matches);

    let proj_dirs = ProjectDirs::from("de", "keienborg", "jlctl");
    let conf_dir = if let Some(proj_dirs) = proj_dirs {
       Some(proj_dirs.config_dir().to_owned())
    } else {
       None
    };
    let mut profiles = if let Some(ref conf_dir) = conf_dir {
        let path = conf_dir.join("profiles.json");
        let exists = path.exists();
        let path = path.to_str();
        if !exists {
            Vec::new()
        } else if let Some(path) = path {
            match load_profiles(path) {
                Ok(profiles) => profiles,
                Err(e) => {
                    eprintln!("Warning: Could not load profiles. Error: {}", e);
                    Vec::new()
                }
            }
        } else {
            eprintln!("Warning: Could not determine configuration directory. Profiles will not be loaded.");
            Vec::new()
        }
    } else {
        eprintln!("Warning: Couldn't load any profiles.");
        Vec::new()
    };

    // Actions that work on the saved profiles alone and need neither a
    // selected profile nor connection data.
    match action {
        Action::Profiles(ProfilesAction::List) => {
            print_profiles(&profiles);
            return Ok(());
        }
        Action::Profiles(ProfilesAction::Update { .. } | ProfilesAction::Delete) if profiles.is_empty() => {
            bail!("No saved profiles available. Create one with 'jlctl profiles create'.");
        }
        _ => {}
    }

    let mut stored_password: Option<String> = None;

    let profiles_index =  if profiles.is_empty() {
        if profile_param.is_some() {
            eprintln!("Warning: No profiles are available. The provided profile parameter will be ignored.");
        };
        if profile_name.is_some() {
            eprintln!("Warning: No profiles are available. The provided profile name parameter will be ignored.");
        };
        if profile_id.is_some() {
            eprintln!("Warning: No profiles are available. The provided profile id parameter will be ignored.");
        };
        let Some(user) = user else {
            bail!("No saved profiles available: -u/--user is required. Save a profile with 'jlctl profiles create' to omit it.");
        };
        let Some(host) = host else {
            bail!("No saved profiles available: -H/--host is required. Save a profile with 'jlctl profiles create' to omit it.");
        };
        let port = port.unwrap_or(&8080);

        let profile = Profile::new(
                None,
                true,
                user.to_string(),
                password.cloned(),
                host.to_string(),
                *port,
                ssl
        );
        profiles.push(profile);
        0
    } else {
        let selection = select_profile(
            &profiles,
            profile_param.map(String::as_str),
            profile_name.map(String::as_str),
            profile_id.map(|id| *id as usize),
        );
        for warning in &selection.warnings {
            eprintln!("Warning: {warning}");
        }
        let mut i = selection.index;
        if let Action::Profiles(ProfilesAction::Create { default, .. }) = action {
            i = create_profile(&mut profiles, i, default);
        }
        stored_password = profiles[i].password.clone();
        profiles[i].apply(&Overrides {
            user: user.map(String::as_str),
            password: password.map(String::as_str),
            host: host.map(String::as_str),
            port: port.copied(),
            ssl: if ssl { Some(true) } else if nossl { Some(false) } else { None },
        });
        i
    };

    match action {
        Action::Profiles(profiles_action) => {
            match profiles_action {
                ProfilesAction::Create { name, default: _, savepassword } => {
                    profiles[profiles_index].name = name;
                    if !savepassword {
                        profiles[profiles_index].password = None;
                    }
                    store(conf_dir.as_deref(), &profiles)?;
                }
                ProfilesAction::List => {
                    unreachable!("'profiles list' is handled before the profile selection");
                },
                ProfilesAction::Current => {
                    println!("Current profile:");
                    println!("================================================================");
                    println!("ID:       {}", profiles_index);
                    println!("{}", profiles[profiles_index]);
                    println!("================================================================");
                },
                ProfilesAction::Update { name, default, savepassword, deletepassword } => {
                    update_profile(&mut profiles, profiles_index, name, default, savepassword, deletepassword, stored_password);
                    store(conf_dir.as_deref(), &profiles)?;
                },
                ProfilesAction::Delete => {
                    if let Some(warning) = delete_profile(&mut profiles, profiles_index) {
                        eprintln!("Warning: {warning}");
                    }
                    store(conf_dir.as_deref(), &profiles)?;
                }
            }
        }
        Action::Cases(cases_action) => {
            let profile = &profiles[profiles_index];
            let Some(password) = profile.password.as_ref() else {
                bail!("No password available. Provide one with -p/--password or save it in the profile.");
            };
            let jlc = JLC::new(&profile.user, password, &profile.host, profile.port, profile.ssl);
            match cases_action {
                CasesAction::List => {
                    let cases = jlc.cases_list().await?;
                    println!("================================================================");
                    if !cases.is_empty() {
                        cases.iter().for_each( |case| {
                            println!("{}", case);
                            println!("================================================================");
                        });
                    } else {
                        println!("No cases found!");
                        println!("================================================================");

                    }
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<ArgMatches, clap::Error> {
        parse_args(std::iter::once("jlctl").chain(args.iter().copied()))
    }

    fn error_kind(args: &[&str]) -> ErrorKind {
        parse(args).expect_err("expected a parse error").kind()
    }

    #[test]
    fn cli_definition_is_valid() {
        build_cli().debug_assert();
    }

    #[test]
    fn port_is_parsed_as_u16() {
        let m = parse(&["-P", "8443", "profiles", "list"]).unwrap();
        assert_eq!(m.get_one::<u16>("port"), Some(&8443));
    }

    #[test]
    fn port_out_of_range_is_rejected() {
        assert_eq!(error_kind(&["-P", "70000", "profiles", "list"]), ErrorKind::ValueValidation);
    }

    #[test]
    fn profileid_is_parsed_as_u16() {
        let m = parse(&["-I", "2", "profiles", "list"]).unwrap();
        assert_eq!(m.get_one::<u16>("profileid"), Some(&2));
    }

    #[test]
    fn profile_selectors_conflict() {
        assert_eq!(error_kind(&["-Q", "a", "-N", "b", "profiles", "list"]), ErrorKind::ArgumentConflict);
        assert_eq!(error_kind(&["-Q", "a", "-I", "0", "profiles", "list"]), ErrorKind::ArgumentConflict);
        assert_eq!(error_kind(&["-N", "a", "-I", "0", "profiles", "list"]), ErrorKind::ArgumentConflict);
    }

    #[test]
    fn ssl_and_nossl_conflict() {
        assert_eq!(error_kind(&["-s", "--nossl", "profiles", "list"]), ErrorKind::ArgumentConflict);
    }

    #[test]
    fn ssl_flags_are_read() {
        let m = parse(&["-s", "profiles", "list"]).unwrap();
        assert!(m.get_flag("ssl"));
        assert!(!m.get_flag("nossl"));
        let m = parse(&["--nossl", "profiles", "list"]).unwrap();
        assert!(!m.get_flag("ssl"));
        assert!(m.get_flag("nossl"));
    }

    #[test]
    fn global_options_are_accepted_after_the_command() {
        let read = |m: &ArgMatches| (
            m.get_one::<String>("profilename").cloned(),
            m.get_one::<String>("user").cloned(),
            m.get_one::<u16>("port").copied(),
            m.get_flag("ssl"),
        );
        let expected = (Some("office".to_string()), Some("admin".to_string()), Some(8443), true);
        for args in [
            &["-N", "office", "-u", "admin", "-P", "8443", "-s", "cases", "list"][..],
            &["cases", "list", "-N", "office", "-u", "admin", "-P", "8443", "-s"][..],
            &["cases", "-N", "office", "list", "-u", "admin", "-P", "8443", "-s"][..],
            &["-N", "office", "cases", "list", "-u", "admin", "-P", "8443", "-s"][..],
        ] {
            let m = parse(args).unwrap();
            assert_eq!(read(&m), expected, "args: {args:?}");
            assert_eq!(parse_action(&m), Action::Cases(CasesAction::List), "args: {args:?}");
        }
    }

    #[test]
    fn global_and_subcommand_options_can_be_mixed() {
        let m = parse(&["profiles", "update", "-P", "8443", "-S", "-N", "office"]).unwrap();
        assert_eq!(m.get_one::<u16>("port"), Some(&8443));
        assert_eq!(m.get_one::<String>("profilename").map(String::as_str), Some("office"));
        assert_eq!(
            parse_action(&m),
            Action::Profiles(ProfilesAction::Update { name: None, default: false, savepassword: true, deletepassword: false })
        );
    }

    #[test]
    fn global_conflicts_are_detected_across_positions() {
        assert_eq!(error_kind(&["-s", "cases", "list", "--nossl"]), ErrorKind::ArgumentConflict);
        assert_eq!(error_kind(&["-Q", "a", "cases", "list", "-N", "b"]), ErrorKind::ArgumentConflict);
        assert_eq!(error_kind(&["cases", "list", "-N", "a", "-I", "0"]), ErrorKind::ArgumentConflict);
        assert_eq!(error_kind(&["-N", "a", "profiles", "-I", "0", "current"]), ErrorKind::ArgumentConflict);
        assert_eq!(error_kind(&["profiles", "-Q", "a", "update", "-I", "0"]), ErrorKind::ArgumentConflict);
    }

    #[test]
    fn single_global_options_raise_no_conflict() {
        // `check_global_conflicts` must not report flags that were not given
        // (flags have the default value `false`, which is no command line value).
        for args in [
            &["-s", "cases", "list"][..],
            &["cases", "list", "--nossl"][..],
            &["-N", "a", "cases", "list"][..],
            &["cases", "list", "-I", "0"][..],
            &["-Q", "a", "cases", "list", "-s"][..],
        ] {
            assert!(parse(args).is_ok(), "args: {args:?}");
        }
    }

    #[test]
    fn global_port_is_validated_after_the_command() {
        assert_eq!(error_kind(&["cases", "list", "-P", "70000"]), ErrorKind::ValueValidation);
    }

    #[test]
    fn update_savepassword_and_deletepassword_conflict() {
        assert_eq!(error_kind(&["profiles", "update", "-S", "-D"]), ErrorKind::ArgumentConflict);
    }

    #[test]
    fn missing_subcommand_shows_help_or_error() {
        assert_eq!(error_kind(&[]), ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand);
        assert_eq!(error_kind(&["profiles"]), ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand);
        assert_eq!(error_kind(&["cases"]), ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand);
        assert_eq!(error_kind(&["-u", "x"]), ErrorKind::MissingSubcommand);
    }

    #[test]
    fn unknown_subcommand_is_rejected() {
        assert_eq!(error_kind(&["foo"]), ErrorKind::InvalidSubcommand);
        assert_eq!(error_kind(&["profiles", "foo"]), ErrorKind::InvalidSubcommand);
    }

    #[test]
    fn parse_action_profiles_create() {
        let m = parse(&["profiles", "create", "-n", "x", "-d", "-S"]).unwrap();
        assert_eq!(
            parse_action(&m),
            Action::Profiles(ProfilesAction::Create { name: Some("x".into()), default: true, savepassword: true })
        );
        let m = parse(&["profiles", "create"]).unwrap();
        assert_eq!(
            parse_action(&m),
            Action::Profiles(ProfilesAction::Create { name: None, default: false, savepassword: false })
        );
    }

    #[test]
    fn parse_action_profiles_update() {
        let m = parse(&["profiles", "update", "-n", "neu", "-S"]).unwrap();
        assert_eq!(
            parse_action(&m),
            Action::Profiles(ProfilesAction::Update { name: Some("neu".into()), default: false, savepassword: true, deletepassword: false })
        );
        let m = parse(&["profiles", "update", "-d", "-D"]).unwrap();
        assert_eq!(
            parse_action(&m),
            Action::Profiles(ProfilesAction::Update { name: None, default: true, savepassword: false, deletepassword: true })
        );
    }

    #[test]
    fn parse_action_simple_subcommands() {
        let cases = [
            (vec!["profiles", "list"], Action::Profiles(ProfilesAction::List)),
            (vec!["profiles", "current"], Action::Profiles(ProfilesAction::Current)),
            (vec!["profiles", "delete"], Action::Profiles(ProfilesAction::Delete)),
            (vec!["cases", "list"], Action::Cases(CasesAction::List)),
        ];
        for (args, expected) in cases {
            let m = parse(&args).unwrap();
            assert_eq!(parse_action(&m), expected, "args: {args:?}");
        }
    }
}
