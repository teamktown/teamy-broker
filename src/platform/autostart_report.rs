use facet::Facet;

/// Non-secret report of current-user sign-in auto-start registration.
#[derive(Debug, Facet, PartialEq, Eq)]
pub struct AutostartReport {
    pub enabled: bool,
    pub matches_current_executable: bool,
}
