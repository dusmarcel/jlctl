use std::{fs::File, io::{BufReader, Write}};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use anyhow::Result;
use serde::{Serialize, Deserialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub name: Option<String>,
    pub default: bool,
    pub user: String,
    pub password: Option<String>,
    pub host: String,
    pub port: u32,
    pub ssl: bool
}

impl Profile {
    pub fn new(name: Option<String>, default: bool, user: String, password: Option<String>, host: String, port: u32, ssl: bool) -> Self {
        Self { name, default, user, password, host, port, ssl }
    }
}

pub fn load_profiles(path: &str) -> Result<Vec<Profile>> {
    let file = File::open(path)?;
    //if let Ok(file) = File::open(path) {
    let reader = BufReader::new(file);
    let profiles = serde_json::from_reader(reader)?;
    Ok(profiles) // {
    //     Ok(profiles)
    //     } else {
    //         eprintln!("Warning: Could'nt load any profiles.");
    //         None
    //     }
    // } else {
    //     eprintln!("Warning: Could'nt open profiles file. Profiles will not be loaded.");
    //     None
    // }
}

pub fn save_profiles(path: &str, profiles: &Vec<Profile>) -> Result<()> {
    let mut file = File::create(path)?;
    #[cfg(unix)]
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    file.write_all(serde_json::to_string_pretty(&profiles)?.as_bytes())?; 
    Ok(())
}