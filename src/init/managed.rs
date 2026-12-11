//! The files and blocks that loopness manages in a project. `init` and `update` install them with
//! the lock rules. Session S7 adds the skills and the `AGENTS.md` blocks.

use crate::assets;
use crate::assets::sync::{Kind, Managed};

/// The managed files and blocks of this version.
pub fn files() -> Vec<Managed> {
    vec![Managed {
        kind: Kind::File,
        path: ".loopness/.gitignore".to_string(),
        content: assets::get("templates/gitignore")
            .expect("the binary has templates/gitignore")
            .to_vec(),
    }]
}
