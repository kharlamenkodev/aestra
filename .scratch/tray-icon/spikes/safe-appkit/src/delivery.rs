//! Safe worker-to-main delivery: the libdispatch main queue is drained by
//! the main run loop in the common modes, which include menu tracking, so
//! each delivered observation is presented even while the menu is open.
//!
//! `MainThreadBound<Presentation>` is `Send + Sync` for any inner type; its
//! constructor requires a `MainThreadMarker`, and `get(mtm)` is the only
//! access, so the main-thread UI crosses the `Send` closure bound without
//! any first-party `unsafe`. Capturing the raw object does not compile:
//!
//! ```compile_fail
//! use dispatch2::DispatchQueue;
//! use objc2::rc::Retained;
//! use objc2_app_kit::NSStatusItem;
//!
//! fn capture(item: Retained<NSStatusItem>) {
//!     DispatchQueue::main().exec_async(move || drop(item));
//! }
//! ```

use std::sync::Arc;

use dispatch2::{DispatchQueue, MainThreadBound};
use objc2::MainThreadMarker;

use crate::presentation::{Present, Presentation};
use crate::watchdog::Observation;

pub trait Deliver {
    fn deliver(&self, observation: Observation);
}

pub struct MainQueueDelivery {
    presentation: Arc<MainThreadBound<Presentation>>,
}

impl MainQueueDelivery {
    pub fn new(presentation: Arc<MainThreadBound<Presentation>>) -> Self {
        Self { presentation }
    }
}

impl Deliver for MainQueueDelivery {
    fn deliver(&self, observation: Observation) {
        let presentation = Arc::clone(&self.presentation);
        DispatchQueue::main().exec_async(move || {
            if let Some(mtm) = MainThreadMarker::new() {
                presentation.get(mtm).present(mtm, &observation);
            }
        });
    }
}
