//! Offline result plotting: the renderer-free reconstruction of a result's
//! field catalog from its self-describing header, the binding of a Vega-Lite
//! spec and result rows against that catalog, and the rendering of the bound
//! spec to a static image through the `vl-convert` subprocess.

mod bind;
mod catalog;
mod render;

pub use render::{OfflinePlot, Plot, PlotFormat};
