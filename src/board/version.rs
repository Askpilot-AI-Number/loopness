//! The version check of the board pane (`docs/scenarios/board.md`): a newer version of loopness in
//! the tags of its repository.

use crate::board::git;
use std::time::Duration;

/// The variable that stops the check: `0`.
pub const ENV_CHECK: &str = "LOOPNESS_VERSION_CHECK";
/// The variable with a different repository of the releases: a mirror, or a test.
pub const ENV_RELEASES: &str = "LOOPNESS_RELEASES";

/// The installed version.
pub const INSTALLED: &str = env!("CARGO_PKG_VERSION");

/// False when the environment stops the check.
pub fn enabled() -> bool {
    std::env::var(ENV_CHECK).map_or(true, |value| value != "0")
}

/// The repository of the releases.
pub fn repository() -> String {
    std::env::var(ENV_RELEASES)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| env!("CARGO_PKG_REPOSITORY").to_string())
}

/// The 3 numbers of a version: `0.2.10` gives [0, 2, 10]. None when the text is not a version.
pub(crate) fn numbers(text: &str) -> Option<Vec<u64>> {
    let parts: Option<Vec<u64>> = text
        .trim()
        .split('.')
        .map(|part| part.parse().ok())
        .collect();
    parts.filter(|parts| parts.len() == 3)
}

/// The longest time of 1 check: a slow network does not stop `board show` for long. The start of a
/// session has a shorter limit (`src/offer.rs`).
pub const TIMEOUT: Duration = Duration::from_secs(15);

/// The newest version in the tags of the repository, or None when the check fails, has no answer
/// after `timeout`, or the repository has no version tag. A version tag is `vX.Y.Z`. `git ls-remote
/// --tags --refs` gives `<commit>\trefs/tags/<tag>` lines. The tags need no login: no credential
/// helper runs, so no window or browser asks for one (`GCM_INTERACTIVE` is for Git Credential
/// Manager).
pub fn latest(repository: &str, timeout: Duration) -> Option<String> {
    let args = [
        "-c",
        "credential.helper=",
        "ls-remote",
        "--tags",
        "--refs",
        repository,
    ];
    let text = git::timed(None, &args, timeout)?;
    text.lines()
        .filter_map(|line| line.split_once("\trefs/tags/v"))
        .filter_map(|(_, version)| numbers(version).map(|key| (key, version.trim())))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, version)| version.to_string())
}

/// The version `remote` when it is newer than `local`, else None.
pub fn newer(local: &str, remote: &str) -> Option<String> {
    let (here, there) = (numbers(local)?, numbers(remote)?);
    (there > here).then(|| remote.trim().to_string())
}

/// The newer version of loopness in the repository of the releases, or None: no newer version, a
/// check that fails or has no answer after `timeout`, or a check that the environment stops.
pub fn check(timeout: Duration) -> Option<String> {
    if !enabled() {
        return None;
    }
    newer(INSTALLED, &latest(&repository(), timeout)?)
}
