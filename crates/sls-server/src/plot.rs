//! Offline result plotting: the renderer-free reconstruction of a result's
//! field catalog from its self-describing header.

// The catalog is consumed by the plot-command tickets that follow; until then
// the reconstruction rules are exercised only from its tests. Narrowly scoped
// to this module; remove once the command binds to it. Reference: clippy
// dead_code.
#[allow(dead_code, reason = "catalog is bound by the upcoming plot command")]
pub(crate) mod catalog;
