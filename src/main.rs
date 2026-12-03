use std::fs::create_dir_all;

use anyhow::{Result, bail};
use clap::{arg, command, value_parser};
use directories::ProjectDirs;

mod action;
use action::{Action, ProfilesAction};
mod profile;
use profile::{Profile, load_profiles, save_profiles};

use jl::JLC;

#[tokio::main]
async fn main() -> Result<()> {
    let cmd = command!()
        .arg(
            arg!(-u --user <USER> "Username for authentication")
        )
        .arg(
            arg!(-p --password <PASSWORD> "Password for authentication")
        )
        .arg(
            arg!(-H --host <HOST> "Host of the j-lawyer-server")
        )
        .arg(
            arg!(-P --port <PORT> "Port of the j-lawyer-server")
                .value_parser(value_parser!(u32))
        )
        .arg(
            arg!(-s --ssl "Use SSL for the connection (https instead of http)")
        )
        .arg(
            arg!(profile: -Q --profile <PROFILE> "id or name of the profile to use")
                .conflicts_with("profilename")
                .conflicts_with("profileid")
        )
        .arg(
            arg!(profilename: -N --profilename <PROFILE_NAME> "Name of the profile to use")
                .conflicts_with("profile")
                .conflicts_with("profileid")
        )
        .arg(
            arg!(profileid: -I --profileid <PROFILE_ID> "ID of the profile to use")
                .value_parser(value_parser!(u32))
                .conflicts_with("profile")
                .conflicts_with("profilename")
        )
        .subcommand(
            command!("profiles")
                .about("Manage profiles for the connection to the j-lawyer server")
                .subcommand(
                    command!("create")
                        .about("Create and savea new profile")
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
                            arg!(-D --deletepassword "Delete the password from the profile")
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
        );

    let matches = cmd.get_matches();
    let user = matches.get_one::<String>("user");
    let password = matches.get_one::<String>("password");
    let host = matches.get_one::<String>("host");
    let port = matches.get_one::<u32>("port");
    let ssl = matches.get_flag("ssl");
    let profile_param = matches.get_one::<String>("profile");
    let profile_name = matches.get_one::<String>("profilename");
    let profile_id = matches.get_one::<u32>("profileid");

    let action = match matches.subcommand() {
            Some(("profiles", matches)) => {
                match matches.subcommand() {
                    Some(("create", _)) => {
                        Action::Profiles(ProfilesAction::Create)
                    }
                    Some(("list", _)) => {
                        Action::Profiles(ProfilesAction::List)
                    }
                    Some(("current", _)) => {
                        Action::Profiles(ProfilesAction::Current)
                    }
                    Some(("update", _)) => {
                        Action::Profiles(ProfilesAction::Update)
                    }
                    Some(("delete", _)) => {
                        Action::Profiles(ProfilesAction::Delete)
                    }
                    Some(("add", _)) => {
                        Action::Profiles(ProfilesAction::Create)
                    }
                    _ => {
                        unreachable!("Invalid subcommand! Type 'jlctl profiles help' for usage information.");
                    }
                }
            }
            Some(("cases", _)) => {
                Action::Cases
            }
            _ => {
                unreachable!("Invalid subcommand! Type 'jlctl help' for usage information.");
            }
        };

    let proj_dirs = ProjectDirs::from("de", "keienborg", "jlctl");
    let conf_dir = if let Some(proj_dirs) = proj_dirs {
       Some(proj_dirs.config_dir().to_owned())
    } else {
       None
    };
    let mut profiles = if let Some(ref conf_dir) = conf_dir {
        let path = conf_dir.join("profiles.json");
        let path = path.to_str();
        if let Some(path) = path {
            match load_profiles(path) {
                Ok(profiles) => profiles,
                Err(e) => {
                    eprintln!("Warning: Could not load profiles. Eror: {}", e);
                    Vec::new()
                }
            }
        } else {
            eprintln!("Warning: Could not determine configuration directory. Profiles will not be loaded.");
            Vec::new()
        }
    } else {
        eprintln!("Warning: Could'nt load any profiles.");
        Vec::new()
    };

    let profiles_index =  if profiles.is_empty() {
        let Some(user) = user else {
            bail!("User is required when no profiles are available.");
        };
        let Some(host) = host else {
            bail!("Host is required when no profiles are available.");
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
        if action == Action::Profiles(ProfilesAction::Create) {
            if let Some(conf_dir) = conf_dir {
                create_dir_all(&conf_dir)?;
                let path = conf_dir.join("profiles.json");
                let path = path.to_str();
                if let Some(path) = path {
                    save_profiles(path, &profiles)?;
                } else {
                    eprintln!("Error: Could'nt determine configuration directory. Profiles will not be saved!");
                }
            }
        }
        0
    } else {
        let mut i = 0;
        while i < profiles.len() {
            if profiles[i].default {
                break;
            }
            i += 1;
        }
        if action == Action::Profiles(ProfilesAction::Create) {
            profiles.push(profiles[1].clone());
        }
        let mut profile = profiles[i].clone();
        if let Some(user) = user {
            profile.user = user.to_string();
        };
        if let Some(password) = password {
            profile.password = Some(password.to_string());
        } else {
            if profile.password.is_none() {
                eprintln!("Warning: No password provided and no password saved in the profile. The connection may fail.");
            }
        };
        if let Some(host) = host {
            profile.host = host.to_string();
        };
        if let Some(port) = port {
            profile.port = *port;
        };
        if profile.ssl != ssl {
            profile.ssl = ssl;
        }
        profile.default = false;

        if action == Action::Profiles(ProfilesAction::Create) {
            if let Some(conf_dir) = conf_dir {
                create_dir_all(&conf_dir)?;
                let path = conf_dir.join("profiles.json");
                let path = path.to_str();
                if let Some(path) = path {
                    save_profiles(path, &profiles)?;
                } else {
                    eprintln!("Error: Could'nt determine configuration directory. Profiles will not be saved!");
                }
            }
            profiles.len() - 1
        } else {
            i
        }
    };

    match action {
        Action::Profiles(profiles_action) => {
            match profiles_action {
                ProfilesAction::Create => (),
                ProfilesAction::List => {
                    println!("Currently available profiles:");
                    let mut i = 0;
                    for profile in &profiles {
                        println!("ID = {}", i);
                        println!("{:#?}", profile);
                        i += 1;
                    }
                },
                ProfilesAction::Current => {
                    println!("Current profile:");
                    println!("ID = {}", profiles_index);
                    println!("{:#?}", profiles[profiles_index]);
                },
                ProfilesAction::Update => (),
                ProfilesAction::Delete => (),
            }
        }
        Action::Cases => {
            let profile = profiles[profiles_index].clone();
            let jlc = JLC::new(profile.user, profile.password.unwrap(), profile.host, profile.port, profile.ssl);

            let response = jlc.execute().await?;

            println!("{response:?}");

            let text = response.text().await?;
            println!("{text:?}");
        }
    }

    Ok(())
}
