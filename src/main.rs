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
                        let deletepassword = matches.get_flag("deletepassword");
                        Action::Profiles(ProfilesAction::Update { name: name.cloned(), default, deletepassword })
                    }
                    Some(("delete", _)) => {
                        Action::Profiles(ProfilesAction::Delete)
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
                    eprintln!("Warning: Could not load profiles. Error: {}", e);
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
        if profile_param.is_some() {
            eprintln!("Warning: No profiles are available. The provided profile parameter will be ignored.");
        };
        if profile_name.is_some() {
            eprintln!("Warning: No profiles are available. The provided profile name parameterwill be ignored.");
        };
        if profile_id.is_some() {
            eprintln!("Warning: No profiles are available. The provided profile id parameter will be ignored.");
        };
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
        0
    } else {
        let mut i :usize = 0;
        let mut usedefault = true;
        if let Some(profile) = profile_param {
            for j in 0..profiles.len() {
                if let Some(ref profile_name) = profiles[j].name {
                    if profile_name == profile && profiles[j].default {
                        i = j;
                        usedefault = false;
                        break;
                    }
                }
            }
            if usedefault {
                for j in 0..profiles.len() {
                    if let Some(ref profile_name) = profiles[j].name {
                        if profile_name == profile {
                            i = j;
                            usedefault = false;
                            break;
                        }
                    }
                }
            }
            if usedefault {
                if let Ok(id) = profile.parse::<u32>() {
                    if id < profiles.len() as u32 {
                        i = id as usize;
                        usedefault = false;
                    }
                }                
            }
            if usedefault {
                eprintln!("Warning: Profile parameter '{profile}' is given, but no profile with this name or id was found. Using the default profile.");
            }         
        }
        if let Some(name) = profile_name {
            for j in 0..profiles.len() {
                if let Some(ref profile_name) = profiles[j].name {
                    if profile_name == name && profiles[j].default {
                        i = j;
                        usedefault = false;
                        break;
                    }
                }
            }
            if usedefault {
                for j in 0..profiles.len() {
                    if let Some(ref profile_name) = profiles[j].name {
                        if profile_name == name {
                            i = j;
                            usedefault = false;
                            break;
                        }
                    }
                }
                eprintln!("Warning: Profile name '{name}' is given, but no profile with this name was found. Using the default profile.");
            }
        }
        if let Some(id) = profile_id {
            if *id < profiles.len() as u32 {
                i = *id as usize;
                usedefault = false;
            } else {
                eprintln!("Warning: Profile id {id} is given, but the last available profile has an id of {}. Using the default profile.", profiles.len() - 1);
            }
        }
        if usedefault {
            while i < profiles.len() {
                if profiles[i].default {
                    break;
                }
                i += 1;
            }
            if i >= profiles.len() {
                eprintln!("Warning: No default profile found. Using the first available profile.");
                i = 0;
            }
        }
        match action {
            Action::Profiles(ProfilesAction::Create { name: _, default, savepassword: _ }) => {
                if default {
                    for j in 0..profiles.len() {
                        profiles[j].default = false;
                    }
                }
                profiles.push(profiles[i].clone());
                i = profiles.len() - 1 ;
                profiles[i].default = default;

            }
            _ => (),
        }
        if let Some(user) = user {
            profiles[i].user = user.to_string();
        };
        if let Some(password) = password {
            profiles[i].password = Some(password.to_string());
        } else {
            if profiles[i].password.is_none() {
                eprintln!("Warning: No password provided and no password saved in the profile. The connection may fail.");
            }
        };
        if let Some(host) = host {
            profiles[i].host = host.to_string();
        };
        if let Some(port) = port {
            profiles[i].port = *port;
        };
        profiles[i].ssl = ssl;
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
                    if let Some(ref conf_dir) = conf_dir {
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
                ProfilesAction::Update { name, default, deletepassword } => {
                    if let Some(name) = name {
                        profiles[profiles_index].name = Some(name);
                    }
                    if default {
                        for i in 0..profiles.len() {
                            profiles[i].default = false;
                        }
                        profiles[profiles_index].default = true;
                    }
                    if deletepassword {
                        profiles[profiles_index].password = None;
                    }                   
                    if let Some(ref conf_dir) = conf_dir {
                        create_dir_all(&conf_dir)?;
                        let path = conf_dir.join("profiles.json");
                        let path = path.to_str();
                        if let Some(path) = path {
                            save_profiles(path, &profiles)?;
                        } else {
                            eprintln!("Error: Could'nt determine configuration directory. Profiles will not be saved!");
                        }
                    }
                },
                ProfilesAction::Delete => {
                    if profiles[profiles_index].default && profiles.len() > 1 {
                        eprintln!("Warning: You are deleting the default profile. The first available profile will be set as default.");
                        profiles[0].default = true;
                    }
                    profiles.remove(profiles_index);
                    if let Some(ref conf_dir) = conf_dir {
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
