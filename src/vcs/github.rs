//! The GitHub backend of [`VcsHost`], through the GitHub CLI `gh`.
//!
//! Checked with gh 2.100.0 on 2026-12-11: `gh api user` gives the exit code 4 when no account is
//! signed in. `gh repo create OWNER/NAME --private|--public --source DIR --remote NAME` makes a
//! repository from a local git repository.
//!
//! Checked with gh 2.100.0 and its source on 2026-12-20:
//! - `gh pr list --head BRANCH --state all --json FIELDS` gives the newest first, and `[]` with the
//!   exit code 0 when the branch has no pull request. `mergeable` is UNKNOWN until GitHub knows it.
//! - `gh pr checks N --json name,bucket` gives the newest run of each check. With no check, it gives
//!   the exit code 1: `statusCheckRollup` of the list tells that case.
//! - `gh pr merge N --merge --delete-branch` in the repository merges, then puts the checkout on
//!   the base branch, pulls it, and deletes the local branch and the branch on GitHub. A failure
//!   after the merge gives the exit code 1 too.

use super::{Account, Check, PullRequest, PullState, VcsHost, Visibility};
use crate::detect::program::{self, run};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

/// The exit code of `gh api` when no account is signed in.
const SIGNED_OUT: i32 = 4;

/// GitHub, through the gh program at `gh`.
pub struct GitHub {
    pub gh: PathBuf,
}

/// The fields of a pull request in the JSON of `gh pr list`.
const FIELDS: &str = "number,url,state,baseRefName,headRefOid,mergeable,mergeCommit,isCrossRepository,statusCheckRollup";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedPull {
    number: u64,
    url: String,
    state: PullState,
    base_ref_name: String,
    head_ref_oid: String,
    mergeable: String,
    merge_commit: Option<Commit>,
    /// The branch is in a fork.
    is_cross_repository: bool,
    status_check_rollup: Vec<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
struct Commit {
    oid: String,
}

impl GitHub {
    /// GitHub through the gh of the `PATH`.
    pub fn on_path() -> Result<GitHub> {
        let gh = program::find("gh").context("gh is not on the PATH")?;
        Ok(GitHub { gh })
    }

    /// The output of gh with `args` in `folder`, or an error with the text of gh.
    fn output(&self, folder: &Path, args: &[&str]) -> Result<String> {
        let output = Command::new(&self.gh)
            .args(args)
            .current_dir(folder)
            .stdin(Stdio::null())
            .output()
            .context("cannot start gh")?;
        if !output.status.success() {
            bail!(
                "gh {} {} failed: {}",
                args[0],
                args[1],
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// The checks of the pull request `number`.
    fn checks(&self, folder: &Path, number: u64) -> Result<Vec<Check>> {
        let number = number.to_string();
        let args = ["pr", "checks", &number, "--json", "name,bucket"];
        let mut checks: Vec<Check> = serde_json::from_str(&self.output(folder, &args)?)
            .context("gh pr checks gave no valid JSON")?;
        for check in &mut checks {
            // The board sends the name in 1 line of a message.
            check.name = check.name.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        Ok(checks)
    }
}

impl VcsHost for GitHub {
    fn pull_request(&self, folder: &Path, branch: &str) -> Result<Option<PullRequest>> {
        let args = [
            "pr", "list", "--head", branch, "--state", "all", "--json", FIELDS,
        ];
        let mut pulls: Vec<ListedPull> = serde_json::from_str(&self.output(folder, &args)?)
            .context("gh pr list gave no valid JSON")?;
        // A fork can have a branch with the same name: it is not the branch of the folder.
        pulls.retain(|pull| !pull.is_cross_repository);
        // The sort keeps the order of 2 pull requests that are not open: the newest first.
        pulls.sort_by_key(|pull| pull.state != PullState::Open);
        let Some(pull) = pulls.into_iter().next() else {
            return Ok(None);
        };
        let checks = if pull.status_check_rollup.is_empty() {
            Vec::new()
        } else {
            self.checks(folder, pull.number)?
        };
        Ok(Some(PullRequest {
            number: pull.number,
            url: pull.url,
            state: pull.state,
            base: pull.base_ref_name,
            head: pull.head_ref_oid,
            mergeable: match pull.mergeable.as_str() {
                "MERGEABLE" => Some(true),
                "CONFLICTING" => Some(false),
                _ => None,
            },
            merge_commit: pull.merge_commit.map(|commit| commit.oid),
            checks,
        }))
    }

    fn merge(&self, folder: &Path, pull: &PullRequest) -> Result<()> {
        let number = pull.number.to_string();
        let args = [
            "pr",
            "merge",
            &number,
            "--merge",
            "--delete-branch",
            "--match-head-commit",
            &pull.head,
        ];
        self.output(folder, &args).map(|_| ())
    }

    fn account(&self) -> Account {
        let gh = self.gh.as_path();
        // Each call goes through the network, so the 2 calls run at the same time.
        let (user, organizations) = thread::scope(|scope| {
            let organizations =
                scope.spawn(|| api(gh, &["api", "--paginate", "user/orgs", "--jq", ".[].login"]));
            let user = api(gh, &["api", "user", "--jq", ".login"]);
            let organizations = organizations
                .join()
                .expect("the call of the organizations does not panic");
            (user, organizations)
        });
        let login = match user {
            Ok(text) => text.trim().to_string(),
            Err(account) => return account,
        };
        match organizations {
            Ok(text) => Account::SignedIn {
                login,
                organizations: text.lines().map(str::to_string).collect(),
            },
            Err(account) => account,
        }
    }

    fn create_repository(
        &self,
        owner: &str,
        name: &str,
        visibility: Visibility,
        folder: &Path,
    ) -> Result<()> {
        let repository = format!("{owner}/{name}");
        let flag = format!("--{}", visibility.as_str());
        let args = [
            "repo".as_ref(),
            "create".as_ref(),
            repository.as_ref(),
            flag.as_ref(),
            "--source".as_ref(),
            folder.as_os_str(),
            "--remote".as_ref(),
            "origin".as_ref(),
        ];
        let Some(output) = run::<&std::ffi::OsStr>(&self.gh, &args) else {
            bail!("cannot start gh");
        };
        if !output.status.success() {
            bail!(
                "gh repo create {repository} failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        Ok(())
    }
}

fn api(gh: &Path, args: &[&str]) -> Result<String, Account> {
    let Some(output) = run(gh, args) else {
        return Err(Account::Error("cannot start gh".to_string()));
    };
    match output.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
        Some(SIGNED_OUT) => Err(Account::SignedOut),
        _ => {
            let error = String::from_utf8_lossy(&output.stderr);
            Err(Account::Error(
                error
                    .lines()
                    .next()
                    .unwrap_or("gh failed")
                    .trim()
                    .to_string(),
            ))
        }
    }
}
