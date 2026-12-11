//! git, and the VCS host of the project (decision D14). Version 0.1.0 has 1 host: GitHub, through
//! the GitHub CLI `gh`.

pub mod git;
pub mod github;

use anyhow::Result;
use std::path::Path;

/// The state of the account of the person at the VCS host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Account {
    SignedIn {
        login: String,
        organizations: Vec<String>,
    },
    SignedOut,
    /// The host tool failed for a different cause, for example no network. The text is the first
    /// error line.
    Error(String),
}

/// Who can see a new repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    Private,
    Public,
}

impl Visibility {
    pub fn as_str(self) -> &'static str {
        match self {
            Visibility::Private => "private",
            Visibility::Public => "public",
        }
    }
}

/// The operations of loopness on a VCS host.
pub trait VcsHost {
    /// The account of the person, and the organizations that it is a member of.
    fn account(&self) -> Account;

    /// Make the repository `owner/name`, with the git repository in `folder` as its source. The
    /// remote of `folder` gets the name `origin`.
    fn create_repository(
        &self,
        owner: &str,
        name: &str,
        visibility: Visibility,
        folder: &Path,
    ) -> Result<()>;
}
