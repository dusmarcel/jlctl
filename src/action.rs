#[derive(PartialEq)]
pub enum Action {
    Profiles(ProfilesAction),
    Cases
}

#[derive(PartialEq)]
pub enum ProfilesAction {
    Create,
    List,
    Current,
    Update,
    Delete
}