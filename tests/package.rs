//! The scenario SC286 of `docs/scenarios/release.md`: the crate package has each file of `assets/`.

use std::process::Command;

#[test]
fn sc286_the_crate_package() {
    let root = env!("CARGO_MANIFEST_DIR");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let output = loopness::process::output(
        Command::new(cargo)
            .args(["package", "--list", "--allow-dirty", "--locked"])
            .current_dir(root),
    )
    .expect("run cargo package --list");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // Windows can give `\` between the folders of a path.
    let listed = String::from_utf8_lossy(&output.stdout).replace('\\', "/");
    let listed: Vec<&str> = listed.lines().collect();
    let tracked = loopness::process::output(
        Command::new("git")
            .args(["ls-files", "assets"])
            .current_dir(root),
    )
    .expect("run git ls-files");
    let tracked = String::from_utf8_lossy(&tracked.stdout);
    assert!(tracked.lines().count() > 50, "{tracked}");
    let missing: Vec<&str> = tracked
        .lines()
        .filter(|file| !listed.contains(file))
        .collect();
    assert!(missing.is_empty(), "not in the package: {missing:?}");
}
