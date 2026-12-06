#[derive(Debug, PartialEq)]
pub enum Action {
    Profiles(ProfilesAction),
    Cases(CasesAction),
}

#[derive(Debug, PartialEq)]
pub enum ProfilesAction {
    Create { name: Option<String>, default: bool, savepassword: bool },
    List,
    Current,
    Update { name: Option<String>, default: bool, savepassword: bool, deletepassword: bool },
    Delete
}

#[derive(Debug, PartialEq)]
pub enum CasesAction {
    List
}