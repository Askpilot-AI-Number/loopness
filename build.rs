//! Put each file of `assets/` into the binary.
//!
//! The build writes `$OUT_DIR/assets.rs` with 1 `include_bytes!` for each file. `src/assets/mod.rs`
//! includes it. The path of an asset is relative to `assets/` and has `/` on each system.

use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    // For a folder, cargo looks at each file in it to know if the build must run again.
    println!("cargo:rerun-if-changed=assets");
    let root =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"))
            .join("assets");
    let mut files = Vec::new();
    walk(&root, &mut files);
    // The order of the `/` paths as text: `src/assets/mod.rs` finds an asset with a binary search
    // in this order. A sort of the `PathBuf` values gives a different order when a name has a
    // character before `/`, for example `-` in `git-flow`.
    let mut assets: Vec<(String, String)> = files
        .iter()
        .map(|file| {
            let relative: Vec<_> = file
                .strip_prefix(&root)
                .expect("each file is in assets/")
                .components()
                .map(|part| part.as_os_str().to_str().expect("an asset path is UTF-8"))
                .collect();
            let absolute = file.to_str().expect("the repository path is UTF-8");
            (relative.join("/"), absolute.to_string())
        })
        .collect();
    assets.sort();
    let mut out =
        String::from("/// Each file of `assets/`: its path and its bytes, in path order.\n");
    out.push_str("static FILES: &[(&str, &[u8])] = &[\n");
    for (relative, absolute) in &assets {
        out.push_str(&format!(
            "    ({relative:?}, include_bytes!({absolute:?})),\n"
        ));
    }
    out.push_str("];\n");
    let target = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("assets.rs");
    fs::write(target, out).expect("the build can write to OUT_DIR");
}

fn walk(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("the build can read assets/") {
        let path = entry.expect("the build can read assets/").path();
        if path.is_dir() {
            walk(&path, files);
        } else if path.file_name().is_some_and(|name| name != ".DS_Store") {
            files.push(path);
        }
    }
}
