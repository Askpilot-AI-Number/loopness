//! The GitHub account of the person and its organizations, through the GitHub CLI `gh`.
//!
//! Checked with gh 2.100.0 on 2026-12-11: `gh api user` gives the exit code 4 when no account is
//! signed in.

use crate::detect::program::run;
use std::path::Path;
use std::thread;

/// The exit code of `gh api` when no account is signed in.
const SIGNED_OUT: i32 = 4;

/// The state of the GitHub account in gh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Account {
    SignedIn {
        login: String,
        organizations: Vec<String>,
    },
    SignedOut,
    /// gh failed for a different cause, for example no network. The text is the first error line.
    Error(String),
}

/// The account of gh, and the organizations that the account is a member of.
pub fn account(gh: &Path) -> Account {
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
