//! Offline result plotting: the renderer-free reconstruction of a result's
//! field catalog from its self-describing header, and the binding of a
//! Vega-Lite spec and result rows against that catalog.
#[allow(
    dead_code,
    reason = "the catalog and binding are consumed by the upcoming plot command"
)]
pub(crate) mod catalog;

#[allow(
    dead_code,
    reason = "the binding is consumed by the upcoming plot command"
)]
pub(crate) mod bind;
