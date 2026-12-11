//! The embedded assets: each file of the folder `assets/` of the repository.
//!
//! `build.rs` puts each file into the binary. The catalogs are assets. Sessions S7, S8 and S10 add
//! the skills and the templates.

pub mod block;
pub mod render;
pub mod sync;

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

/// The bytes of the asset at `path`, relative to `assets/` with `/`. None if there is no such asset.
pub fn get(path: &str) -> Option<&'static [u8]> {
    FILES
        .binary_search_by(|(name, _)| (*name).cmp(path))
        .ok()
        .map(|at| FILES[at].1)
}

/// Each asset: its path and its bytes, in path order.
pub fn files() -> impl Iterator<Item = (&'static str, &'static [u8])> {
    FILES.iter().copied()
}
