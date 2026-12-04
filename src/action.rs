#[derive(PartialEq)]
pub enum Action {
    Profiles(ProfilesAction),
    Cases
}

#[derive(PartialEq)]
pub enum ProfilesAction {
    Create { name: Option<String>, default: bool, savepassword: bool },
    List,
    Current,
    Update { name: Option<String>, default: bool, deletepassword: bool },
    Delete
}