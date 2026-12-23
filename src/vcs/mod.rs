//! git, and the VCS host of the project (decision D14). Version 0.1.0 has 1 host: GitHub, through
//! the GitHub CLI `gh`.

pub mod git;
pub mod github;

use anyhow::Result;
use serde::{Deserialize, Serialize};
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

/// The state of a pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum PullState {
    Open,
    Merged,
    /// A person closed it with no merge.
    Closed,
}

/// The result of a check of a pull request. The names are the buckets of `gh pr checks` (gh 2.100.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    #[serde(rename = "pass")]
    Success,
    /// The check did not run, or its result is neutral.
    #[serde(rename = "skipping")]
    Skipped,
    #[serde(rename = "fail")]
    Failure,
    #[serde(rename = "cancel")]
    Cancelled,
    #[serde(rename = "pending")]
    Running,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Success => "success",
            Outcome::Skipped => "skipped",
            Outcome::Failure => "failure",
            Outcome::Cancelled => "cancelled",
            Outcome::Running => "running",
        }
    }
}

/// A check of a pull request, in the form of `gh pr checks` (gh 2.100.0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    #[serde(rename = "bucket")]
    pub outcome: Outcome,
    /// The start and the end. The end of a check that runs is in the year 1.
    #[serde(rename = "startedAt", default)]
    pub started: String,
    #[serde(rename = "completedAt", default)]
    pub ended: String,
}

/// The result of all the checks of a pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checks<'a> {
    /// The pull request has no check.
    None,
    /// 1 check or more did not end.
    Running,
    Passed,
    /// Each check ended, and these checks did not pass.
    Failed(Vec<&'a str>),
}

/// A pull request of a branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequest {
    pub number: u64,
    pub url: String,
    pub state: PullState,
    /// The branch that gets the merge.
    pub base: String,
    /// The head commit.
    pub head: String,
    /// True when the host can merge it, false for a conflict. None: the host did not tell it yet.
    pub mergeable: Option<bool>,
    pub merge_commit: Option<String>,
    pub checks: Vec<Check>,
}

impl PullRequest {
    pub fn result(&self) -> Checks<'_> {
        if self.checks.is_empty() {
            return Checks::None;
        }
        if self.ended() < self.checks.len() {
            return Checks::Running;
        }
        let failed = self.failed();
        if failed.is_empty() {
            Checks::Passed
        } else {
            Checks::Failed(failed)
        }
    }

    /// The number of the checks that ended, also the skipped ones.
    pub fn ended(&self) -> usize {
        let ended = |check: &&Check| check.outcome != Outcome::Running;
        self.checks.iter().filter(ended).count()
    }

    /// The names of the checks that ended with no success.
    pub fn failed(&self) -> Vec<&str> {
        self.checks
            .iter()
            .filter(|check| matches!(check.outcome, Outcome::Failure | Outcome::Cancelled))
            .map(|check| check.name.as_str())
            .collect()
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

    /// The pull request of `branch` in the repository of `folder`: the open one, else the newest.
    /// None when the branch has no pull request.
    fn pull_request(&self, folder: &Path, branch: &str) -> Result<Option<PullRequest>>;

    /// Merge the pull request with a merge commit, and delete its branch. The merge runs only while
    /// the head commit is `pull.head`.
    fn merge(&self, folder: &Path, pull: &PullRequest) -> Result<()>;
}
