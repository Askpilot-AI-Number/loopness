//! The GitHub backend of [`VcsHost`], through the GitHub CLI `gh`.
//!
//! Checked with gh 2.100.0 on 2026-12-11: `gh api user` gives the exit code 4 when no account is
//! signed in. `gh repo create OWNER/NAME --private|--public --source DIR --remote NAME` makes a
//! repository from a local git repository.

use super::{Account, VcsHost, Visibility};
use crate::detect::program::run;
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};
use std::thread;

/// The exit code of `gh api` when no account is signed in.
const SIGNED_OUT: i32 = 4;

/// GitHub, through the gh program at `gh`.
pub struct GitHub {
    pub gh: PathBuf,
}

impl VcsHost for GitHub {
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
