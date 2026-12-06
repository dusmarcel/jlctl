use std::{fmt, fs::{File, OpenOptions}, io::{BufReader, Write}};
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

use anyhow::Result;
use serde::{Serialize, Deserialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub name: Option<String>,
    pub default: bool,
    pub user: String,
    pub password: Option<String>,
    pub host: String,
    pub port: u16,
    pub ssl: bool
}

impl Profile {
    pub fn new(name: Option<String>, default: bool, user: String, password: Option<String>, host: String, port: u16, ssl: bool) -> Self {
        Self { name, default, user, password, host, port, ssl }
    }
}

impl std::fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if let Some(ref name) = self.name {
        writeln!(f, "Name:     {}", name)?;
        }
        writeln!(f, "Default:  {}", self.default)?;

        writeln!(f, "User:     {}", self.user)?;
        if self.password.is_some() {
        writeln!(f, "Password: (saved)")?;
        } else {
        writeln!(f, "Password: (not saved)")?;
        }
        writeln!(f, "Host:     {}", self.host)?;
        writeln!(f, "Port:     {}", self.port)?;
        write!(f, "SSL:      {}", self.ssl)
    }
}

/// Connection settings given on the command line that override a profile.
/// `None` leaves the corresponding field unchanged.
#[derive(Debug, Default)]
pub struct Overrides<'a> {
    pub user: Option<&'a str>,
    pub password: Option<&'a str>,
    pub host: Option<&'a str>,
    pub port: Option<u16>,
    /// `Some(true)` for `-s`, `Some(false)` for `--nossl`.
    pub ssl: Option<bool>,
}

impl Profile {
    /// Applies the command line overrides to this profile.
    pub fn apply(&mut self, o: &Overrides) {
        if let Some(user) = o.user {
            self.user = user.to_string();
        }
        if let Some(password) = o.password {
            self.password = Some(password.to_string());
        }
        if let Some(host) = o.host {
            self.host = host.to_string();
        }
        if let Some(port) = o.port {
            self.port = port;
        }
        if let Some(ssl) = o.ssl {
            self.ssl = ssl;
        }
    }
}

/// Makes `profiles[index]` the only default profile.
pub fn set_default(profiles: &mut [Profile], index: usize) {
    for (i, profile) in profiles.iter_mut().enumerate() {
        profile.default = i == index;
    }
}

/// Appends a copy of `profiles[source]` and returns the index of the new profile.
/// With `default` the copy becomes the only default profile, otherwise it is
/// no default profile.
pub fn create_profile(profiles: &mut Vec<Profile>, source: usize, default: bool) -> usize {
    profiles.push(profiles[source].clone());
    let index = profiles.len() - 1;
    if default {
        set_default(profiles, index);
    } else {
        profiles[index].default = false;
    }
    index
}

/// Updates name, default flag and password of `profiles[index]`.
///
/// The password currently in the profile may come from `-p`. It is only kept
/// with `savepassword`; otherwise `stored_password` (the one saved before) is
/// restored. `deletepassword` removes the password.
pub fn update_profile(
    profiles: &mut [Profile],
    index: usize,
    name: Option<String>,
    default: bool,
    savepassword: bool,
    deletepassword: bool,
    stored_password: Option<String>,
) {
    if let Some(name) = name {
        profiles[index].name = Some(name);
    }
    if default {
        set_default(profiles, index);
    }
    if deletepassword {
        profiles[index].password = None;
    } else if !savepassword {
        profiles[index].password = stored_password;
    }
}

/// Removes `profiles[index]`. If it was the default profile and others remain,
/// the first remaining profile becomes the default and a warning is returned.
pub fn delete_profile(profiles: &mut Vec<Profile>, index: usize) -> Option<String> {
    let removed = profiles.remove(index);
    if removed.default && !profiles.is_empty() {
        profiles[0].default = true;
        Some("You are deleting the default profile. The first available profile will be set as default.".to_string())
    } else {
        None
    }
}

/// Result of [`select_profile`]: the index of the chosen profile and any
/// warnings that should be shown to the user.
#[derive(Debug, PartialEq)]
pub struct Selection {
    pub index: usize,
    pub warnings: Vec<String>,
}

/// Index of the profile with the given name. If several profiles share the
/// name, the default profile among them wins, otherwise the first one.
fn find_by_name(profiles: &[Profile], name: &str) -> Option<usize> {
    let has_name = |p: &Profile| p.name.as_deref() == Some(name);
    profiles.iter().position(|p| has_name(p) && p.default)
        .or_else(|| profiles.iter().position(has_name))
}

/// Index of the default profile, or 0 (with a warning) if there is none.
fn default_index(profiles: &[Profile], warnings: &mut Vec<String>) -> usize {
    profiles.iter().position(|p| p.default).unwrap_or_else(|| {
        warnings.push("No default profile found. Using the first available profile.".to_string());
        0
    })
}

/// Chooses the profile to use from the command line selectors.
///
/// * `param` (`-Q`): name first, then id.
/// * `name` (`-N`): name only.
/// * `id` (`-I`): id only.
///
/// Falls back to the default profile (or the first one) with a warning if
/// the requested profile is not found. `profiles` must not be empty.
pub fn select_profile(profiles: &[Profile], param: Option<&str>, name: Option<&str>, id: Option<usize>) -> Selection {
    assert!(!profiles.is_empty(), "select_profile requires at least one profile");
    let mut warnings = Vec::new();

    let found = if let Some(param) = param {
        let found = find_by_name(profiles, param)
            .or_else(|| param.parse::<usize>().ok().filter(|&id| id < profiles.len()));
        if found.is_none() {
            warnings.push(format!("Profile parameter '{param}' is given, but no profile with this name or id was found. Using the default profile."));
        }
        found
    } else if let Some(name) = name {
        let found = find_by_name(profiles, name);
        if found.is_none() {
            warnings.push(format!("Profile name '{name}' is given, but no profile with this name was found. Using the default profile."));
        }
        found
    } else if let Some(id) = id {
        if id < profiles.len() {
            Some(id)
        } else {
            warnings.push(format!("Profile id {id} is given, but the last available profile has an id of {}. Using the default profile.", profiles.len() - 1));
            None
        }
    } else {
        None
    };

    let index = match found {
        Some(index) => index,
        None => default_index(profiles, &mut warnings),
    };
    Selection { index, warnings }
}

pub fn load_profiles(path: &str) -> Result<Vec<Profile>> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let profiles = serde_json::from_reader(reader)?;
    Ok(profiles) 
}

pub fn save_profiles(path: &str, profiles: &[Profile]) -> Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(path)?;
    // `mode` only applies when the file is newly created, so tighten existing files too.
    #[cfg(unix)]
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    file.write_all(serde_json::to_string_pretty(&profiles)?.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Temporary file path that is removed again when dropped.
    struct TempFile(PathBuf);

    impl TempFile {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("jlctl-test-{}-{}.json", std::process::id(), name));
            let _ = std::fs::remove_file(&path);
            Self(path)
        }

        fn path(&self) -> &str {
            self.0.to_str().unwrap()
        }
    }

    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    fn sample_profiles() -> Vec<Profile> {
        vec![
            Profile::new(Some("office".into()), true, "alice".into(), Some("secret".into()), "jl.example.com".into(), 8443, true),
            Profile::new(None, false, "bob".into(), None, "localhost".into(), 8080, false),
        ]
    }

    fn assert_profile_eq(a: &Profile, b: &Profile) {
        assert_eq!(a.name, b.name);
        assert_eq!(a.default, b.default);
        assert_eq!(a.user, b.user);
        assert_eq!(a.password, b.password);
        assert_eq!(a.host, b.host);
        assert_eq!(a.port, b.port);
        assert_eq!(a.ssl, b.ssl);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let tmp = TempFile::new("roundtrip");
        let profiles = sample_profiles();
        save_profiles(tmp.path(), &profiles).unwrap();
        let loaded = load_profiles(tmp.path()).unwrap();
        assert_eq!(loaded.len(), profiles.len());
        for (a, b) in loaded.iter().zip(profiles.iter()) {
            assert_profile_eq(a, b);
        }
    }

    #[test]
    fn save_and_load_empty_list() {
        let tmp = TempFile::new("empty");
        save_profiles(tmp.path(), &Vec::new()).unwrap();
        assert!(load_profiles(tmp.path()).unwrap().is_empty());
    }

    #[test]
    fn save_overwrites_existing_file() {
        let tmp = TempFile::new("overwrite");
        save_profiles(tmp.path(), &sample_profiles()).unwrap();
        let shorter = vec![sample_profiles().remove(1)];
        save_profiles(tmp.path(), &shorter).unwrap();
        let loaded = load_profiles(tmp.path()).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_profile_eq(&loaded[0], &shorter[0]);
    }

    #[test]
    fn load_missing_file_fails() {
        let tmp = TempFile::new("missing");
        assert!(load_profiles(tmp.path()).is_err());
    }

    #[test]
    fn load_invalid_json_fails() {
        let tmp = TempFile::new("invalid");
        std::fs::write(tmp.path(), "{ not json").unwrap();
        assert!(load_profiles(tmp.path()).is_err());
    }

    #[test]
    fn load_accepts_missing_optional_fields() {
        let tmp = TempFile::new("optional");
        std::fs::write(
            tmp.path(),
            r#"[{"default":true,"user":"u","host":"h","port":80,"ssl":false}]"#,
        ).unwrap();
        let loaded = load_profiles(tmp.path()).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, None);
        assert_eq!(loaded[0].password, None);
    }

    #[test]
    fn load_rejects_port_out_of_range() {
        let tmp = TempFile::new("port");
        std::fs::write(
            tmp.path(),
            r#"[{"name":null,"default":true,"user":"u","password":null,"host":"h","port":70000,"ssl":false}]"#,
        ).unwrap();
        assert!(load_profiles(tmp.path()).is_err());
    }

    #[test]
    fn load_rejects_missing_required_field() {
        let tmp = TempFile::new("required");
        std::fs::write(tmp.path(), r#"[{"default":true,"host":"h","port":80,"ssl":false}]"#).unwrap();
        assert!(load_profiles(tmp.path()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn saved_file_is_private() {
        let tmp = TempFile::new("perms");
        save_profiles(tmp.path(), &sample_profiles()).unwrap();
        let mode = std::fs::metadata(tmp.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn display_full_profile() {
        let p = &sample_profiles()[0];
        let s = p.to_string();
        assert!(s.contains("Name:     office\n"));
        assert!(s.contains("Default:  true\n"));
        assert!(s.contains("User:     alice\n"));
        assert!(s.contains("Password: (saved)\n"));
        assert!(!s.contains("secret"));
        assert!(s.contains("Host:     jl.example.com\n"));
        assert!(s.contains("Port:     8443\n"));
        assert!(s.contains("SSL:      true"));
    }

    fn named(name: Option<&str>, default: bool) -> Profile {
        Profile::new(name.map(Into::into), default, "u".into(), None, "h".into(), 80, false)
    }

    /// 0: "a", 1: "b" (default), 2: unnamed, 3: "1"
    fn selection_profiles() -> Vec<Profile> {
        vec![
            named(Some("a"), false),
            named(Some("b"), true),
            named(None, false),
            named(Some("1"), false),
        ]
    }

    #[test]
    fn select_without_selector_uses_default() {
        let s = select_profile(&selection_profiles(), None, None, None);
        assert_eq!(s, Selection { index: 1, warnings: vec![] });
    }

    #[test]
    fn select_without_default_uses_first_with_warning() {
        let profiles = vec![named(Some("a"), false), named(Some("b"), false)];
        let s = select_profile(&profiles, None, None, None);
        assert_eq!(s.index, 0);
        assert_eq!(s.warnings.len(), 1);
        assert!(s.warnings[0].contains("No default profile"));
    }

    #[test]
    fn select_by_name_without_warning() {
        let s = select_profile(&selection_profiles(), None, Some("a"), None);
        assert_eq!(s, Selection { index: 0, warnings: vec![] });
    }

    #[test]
    fn select_by_unknown_name_falls_back_with_warning() {
        let s = select_profile(&selection_profiles(), None, Some("zzz"), None);
        assert_eq!(s.index, 1);
        assert_eq!(s.warnings.len(), 1);
        assert!(s.warnings[0].contains("'zzz'"));
    }

    #[test]
    fn select_by_name_is_not_interpreted_as_id() {
        // -N only matches names: "2" is no profile name here.
        let s = select_profile(&selection_profiles(), None, Some("2"), None);
        assert_eq!(s.index, 1);
        assert_eq!(s.warnings.len(), 1);
    }

    #[test]
    fn select_by_name_prefers_default_among_duplicates() {
        let profiles = vec![named(Some("x"), false), named(Some("x"), true), named(Some("x"), false)];
        let s = select_profile(&profiles, None, Some("x"), None);
        assert_eq!(s, Selection { index: 1, warnings: vec![] });
    }

    #[test]
    fn select_by_name_takes_first_among_duplicates_without_default() {
        let profiles = vec![named(Some("y"), true), named(Some("x"), false), named(Some("x"), false)];
        let s = select_profile(&profiles, None, Some("x"), None);
        assert_eq!(s, Selection { index: 1, warnings: vec![] });
    }

    #[test]
    fn select_by_id() {
        let s = select_profile(&selection_profiles(), None, None, Some(2));
        assert_eq!(s, Selection { index: 2, warnings: vec![] });
    }

    #[test]
    fn select_by_id_out_of_range_falls_back_with_warning() {
        let s = select_profile(&selection_profiles(), None, None, Some(4));
        assert_eq!(s.index, 1);
        assert_eq!(s.warnings.len(), 1);
        assert!(s.warnings[0].contains("id of 3"));
    }

    #[test]
    fn select_by_param_name() {
        let s = select_profile(&selection_profiles(), Some("a"), None, None);
        assert_eq!(s, Selection { index: 0, warnings: vec![] });
    }

    #[test]
    fn select_by_param_id() {
        let s = select_profile(&selection_profiles(), Some("2"), None, None);
        assert_eq!(s, Selection { index: 2, warnings: vec![] });
    }

    #[test]
    fn select_by_param_prefers_name_over_id() {
        // Profile 3 is named "1" and wins over the profile with id 1.
        let s = select_profile(&selection_profiles(), Some("1"), None, None);
        assert_eq!(s, Selection { index: 3, warnings: vec![] });
    }

    #[test]
    fn select_by_param_unknown_falls_back_with_warning() {
        for param in ["zzz", "99"] {
            let s = select_profile(&selection_profiles(), Some(param), None, None);
            assert_eq!(s.index, 1, "param: {param}");
            assert_eq!(s.warnings.len(), 1, "param: {param}");
        }
    }

    #[test]
    fn select_fallback_without_default_gives_two_warnings() {
        let profiles = vec![named(Some("a"), false)];
        let s = select_profile(&profiles, None, Some("zzz"), None);
        assert_eq!(s.index, 0);
        assert_eq!(s.warnings.len(), 2);
    }

    fn defaults(profiles: &[Profile]) -> Vec<bool> {
        profiles.iter().map(|p| p.default).collect()
    }

    #[test]
    fn apply_without_overrides_changes_nothing() {
        let mut p = sample_profiles().remove(0);
        p.apply(&Overrides::default());
        assert_profile_eq(&p, &sample_profiles()[0]);
    }

    #[test]
    fn apply_sets_given_fields_only() {
        let mut p = sample_profiles().remove(0);
        p.apply(&Overrides { user: Some("carol"), port: Some(9000), ..Default::default() });
        assert_eq!(p.user, "carol");
        assert_eq!(p.port, 9000);
        assert_eq!(p.host, "jl.example.com");
        assert_eq!(p.password.as_deref(), Some("secret"));
        assert!(p.ssl);
    }

    #[test]
    fn apply_sets_password_and_host() {
        let mut p = sample_profiles().remove(1);
        p.apply(&Overrides { password: Some("pw"), host: Some("other"), ..Default::default() });
        assert_eq!(p.password.as_deref(), Some("pw"));
        assert_eq!(p.host, "other");
    }

    #[test]
    fn apply_ssl_only_when_given() {
        let mut p = sample_profiles().remove(0); // ssl = true
        p.apply(&Overrides::default());
        assert!(p.ssl, "ssl must not be reset without -s/--nossl");
        p.apply(&Overrides { ssl: Some(false), ..Default::default() });
        assert!(!p.ssl);
        p.apply(&Overrides { ssl: Some(true), ..Default::default() });
        assert!(p.ssl);
    }

    #[test]
    fn set_default_leaves_exactly_one_default() {
        let mut profiles = vec![named(None, true), named(None, true), named(None, false)];
        set_default(&mut profiles, 2);
        assert_eq!(defaults(&profiles), [false, false, true]);
    }

    #[test]
    fn create_profile_as_default() {
        let mut profiles = selection_profiles(); // default: 1
        let i = create_profile(&mut profiles, 0, true);
        assert_eq!(i, 4);
        assert_eq!(profiles[4].name.as_deref(), Some("a"));
        assert_eq!(defaults(&profiles), [false, false, false, false, true]);
    }

    #[test]
    fn create_profile_from_default_without_flag_is_no_default() {
        let mut profiles = selection_profiles(); // default: 1
        let i = create_profile(&mut profiles, 1, false);
        assert_eq!(i, 4);
        assert_eq!(profiles[4].name.as_deref(), Some("b"));
        assert_eq!(defaults(&profiles), [false, true, false, false, false]);
    }

    #[test]
    fn update_profile_name_and_default() {
        let mut profiles = selection_profiles();
        update_profile(&mut profiles, 2, Some("neu".into()), true, false, false, None);
        assert_eq!(profiles[2].name.as_deref(), Some("neu"));
        assert_eq!(defaults(&profiles), [false, false, true, false]);
    }

    #[test]
    fn update_profile_without_name_keeps_name() {
        let mut profiles = selection_profiles();
        update_profile(&mut profiles, 0, None, false, false, false, None);
        assert_eq!(profiles[0].name.as_deref(), Some("a"));
        assert_eq!(defaults(&profiles), [false, true, false, false]);
    }

    #[test]
    fn update_profile_password_from_command_line_is_not_saved_by_default() {
        let mut profiles = selection_profiles();
        profiles[0].password = Some("from -p".into());
        update_profile(&mut profiles, 0, None, false, false, false, Some("stored".into()));
        assert_eq!(profiles[0].password.as_deref(), Some("stored"));

        profiles[0].password = Some("from -p".into());
        update_profile(&mut profiles, 0, None, false, false, false, None);
        assert_eq!(profiles[0].password, None);
    }

    #[test]
    fn update_profile_savepassword_keeps_command_line_password() {
        let mut profiles = selection_profiles();
        profiles[0].password = Some("from -p".into());
        update_profile(&mut profiles, 0, None, false, true, false, Some("stored".into()));
        assert_eq!(profiles[0].password.as_deref(), Some("from -p"));
    }

    #[test]
    fn update_profile_deletepassword_removes_password() {
        let mut profiles = selection_profiles();
        profiles[0].password = Some("stored".into());
        update_profile(&mut profiles, 0, None, false, false, true, Some("stored".into()));
        assert_eq!(profiles[0].password, None);
    }

    #[test]
    fn delete_default_profile_at_index_0_moves_default() {
        let mut profiles = vec![named(Some("a"), true), named(Some("b"), false), named(Some("c"), false)];
        let warning = delete_profile(&mut profiles, 0);
        assert!(warning.is_some());
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].name.as_deref(), Some("b"));
        assert_eq!(defaults(&profiles), [true, false]);
    }

    #[test]
    fn delete_default_profile_elsewhere_moves_default_to_first() {
        let mut profiles = selection_profiles(); // default: 1
        assert!(delete_profile(&mut profiles, 1).is_some());
        assert_eq!(defaults(&profiles), [true, false, false]);
    }

    #[test]
    fn delete_non_default_profile_keeps_default() {
        let mut profiles = selection_profiles(); // default: 1
        assert!(delete_profile(&mut profiles, 0).is_none());
        assert_eq!(profiles.len(), 3);
        assert_eq!(defaults(&profiles), [true, false, false]);
        assert_eq!(profiles[0].name.as_deref(), Some("b"));
    }

    #[test]
    fn delete_last_profile_leaves_empty_list() {
        let mut profiles = vec![named(Some("a"), true)];
        assert!(delete_profile(&mut profiles, 0).is_none());
        assert!(profiles.is_empty());
    }

    #[test]
    fn display_profile_without_name_and_password() {
        let p = &sample_profiles()[1];
        let s = p.to_string();
        assert!(!s.contains("Name:"));
        assert!(s.contains("Password: (not saved)\n"));
    }
}