//! The AppKit status item, its Aestra Cell Mesh menu, and the proven safe
//! main-thread event path.
//!
//! The main thread builds and owns the native presentation; one worker runs
//! the portable session and hands each immutable observation to the main
//! queue through `Arc<MainThreadBound<Presentation>>`. The main queue is
//! drained in the common run-loop modes, which include menu tracking, so
//! every observation is presented even while the menu is open. No selector,
//! delegate, subclass, timer, or first-party `unsafe` appears here; click to
//! open is supplied by AppKit from `setMenu`.

use crate::lease::{Activation, CompanionLease};
use crate::presence::{Observation, Presence};
use crate::session::Cancellation;
use crate::session::{Cancel, Present, Run, RunUntil, Session};
use dispatch2::{DispatchQueue, MainThreadBound};
use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSColor, NSImage, NSImageView, NSMenu,
    NSMenuItem, NSStatusBar, NSStatusItem, NSTextField, NSVariableStatusItemLength, NSView,
};
use objc2_foundation::{NSData, NSPoint, NSRect, NSSize, NSString};
use sls_server::Failure;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use uuid::Uuid;

const OBSERVATION_PAUSE: Duration = Duration::from_secs(1);
/// The maximum age of a verified presentation before the main thread
/// invalidates green.
const FRESHNESS: Duration = Duration::from_secs(5);
const MENU_WIDTH: f64 = 240.0;
const HEADER_HEIGHT: f64 = 64.0;
const ROW_HEIGHT: f64 = 24.0;
const LOGO_SIDE: f64 = 36.0;
const INDICATOR_SIDE: f64 = 12.0;
const MENU_BAR_SIDE: f64 = 18.0;

/// The embedded monochrome Cell Mesh template artwork of the menu bar item.
const MENU_BAR_TEMPLATE: &[u8] = include_bytes!("../../assets/aestra-menubar-template-36.png");
/// The embedded transparent Cell Mesh symbol artwork of the menu header.
const MENU_SYMBOL: &[u8] = include_bytes!("../../assets/aestra-menu-symbol-72.png");

/// The menu bar companion bound to the selected runtime and expected boot.
/// Its run claims the companion lease before any native resource, refuses a
/// duplicate activation for the same boot, and releases the lease when the
/// process exits on a verified stop (`terminate`), with the run-loop return
/// path as a defensive fallback.
pub struct Companion {
    runtime: PathBuf,
    expected: Uuid,
}

impl Companion {
    /// Bind the runtime location and expected boot identity without touching
    /// the desktop or the network.
    pub fn new(runtime: PathBuf, expected: Uuid) -> Self {
        Self { runtime, expected }
    }
}

impl Run for Companion {
    fn run(&self) -> Result<(), Failure> {
        let lease = match CompanionLease::new(&self.runtime, self.expected).acquire()? {
            Activation::Redundant => return Ok(()),
            Activation::Owned(lease) => lease,
        };
        let mtm =
            MainThreadMarker::new().ok_or("the tray companion must start on the main thread")?;
        let application = NSApplication::sharedApplication(mtm);
        application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let presentation = Arc::new(MainThreadBound::new(Presentation::acquire(mtm)?, mtm));
        let runtime = self.runtime.clone();
        let expected = self.expected;
        let delivered = Arc::clone(&presentation);
        let cancellation = Cancellation::new();
        let cancelled = cancellation.clone();
        let worker = std::thread::spawn(move || {
            Session::new(
                Presence::new(&runtime, expected),
                MainQueueDelivery::new(delivered),
                OBSERVATION_PAUSE,
                FRESHNESS,
            )
            .run_until(&cancelled)
        });
        application.run();
        // A verified stop terminates the application, releasing the lease with
        // the process (`terminate` exits without returning). This fallback runs
        // only if the run loop returns for any other reason, and still cancels
        // the worker and releases the lease in order.
        cancellation.cancel();
        worker.join().map_err(|_| "observation worker panicked")??;
        Arc::into_inner(presentation)
            .ok_or("presentation is still shared after the worker joined")?
            .into_inner(mtm);
        drop(lease);
        Ok(())
    }
}

/// Main-thread presentation behavior of one observation.
trait NativePresent {
    fn present(&self, mtm: MainThreadMarker, observation: &Observation);
}

/// Embedded raster artwork with its display side in points.
struct Artwork {
    bytes: &'static [u8],
    side: f64,
}

impl Artwork {
    /// Decode the embedded bytes into an image at the display size.
    fn decode(&self) -> Result<Retained<NSImage>, Failure> {
        let image = NSImage::initWithData(NSImage::alloc(), &NSData::from_vec(self.bytes.to_vec()))
            .ok_or("embedded Aestra Cell Mesh artwork is not a readable image")?;
        image.setSize(NSSize::new(self.side, self.side));
        Ok(image)
    }
}

/// The owned native presentation: the menu bar icon, the Aestra Cell Mesh
/// header, and the version row, all mutated live by delivered observations.
struct Presentation {
    icon: MenuBarIcon,
    header: Header,
    version_row: VersionRow,
}

impl Presentation {
    /// Acquire the status item, its Cell Mesh menu, and every composed view.
    fn acquire(mtm: MainThreadMarker) -> Result<Self, Failure> {
        let header = Header::acquire(mtm)?;
        let version_row = VersionRow::acquire(mtm);
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        menu.addItem(&header.item(mtm));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&version_row.item(mtm));
        let icon = MenuBarIcon::acquire(mtm)?;
        icon.attach(&menu);
        Ok(Self {
            icon,
            header,
            version_row,
        })
    }
}

impl NativePresent for Presentation {
    fn present(&self, mtm: MainThreadMarker, observation: &Observation) {
        match observation {
            Observation::Running { version } => {
                self.header.show("Running", &NSColor::systemGreenColor());
                self.version_row.show(&format!("Version {version}"));
            }
            Observation::Unknown { cause, detail } => {
                eprintln!("aestra tray: status observation failed ({cause:?}): {detail}");
                self.header.show("Unknown", &NSColor::systemGrayColor());
                self.version_row.show("Version unavailable");
            }
            Observation::Stopped => {
                self.icon.remove();
                NSApplication::sharedApplication(mtm).terminate(None);
            }
        }
    }
}

/// The menu bar status item carrying the Cell Mesh template artwork.
struct MenuBarIcon {
    item: Retained<NSStatusItem>,
}

impl MenuBarIcon {
    /// Acquire the status item with its monochrome template image.
    fn acquire(mtm: MainThreadMarker) -> Result<Self, Failure> {
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        let template = Artwork {
            bytes: MENU_BAR_TEMPLATE,
            side: MENU_BAR_SIDE,
        }
        .decode()?;
        template.setTemplate(true);
        if let Some(button) = item.button(mtm) {
            button.setImage(Some(&template));
        }
        Ok(Self { item })
    }

    /// Attach the composed menu to the status item.
    fn attach(&self, menu: &NSMenu) {
        self.item.setMenu(Some(menu));
    }

    /// Remove the status item from the menu bar.
    fn remove(&self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}

/// The menu's composed header: the Cell Mesh symbol, the `Aestra server`
/// title, and the dot indicator with its status line.
struct Header {
    view: Retained<NSView>,
    logo: Retained<NSImageView>,
    status: Retained<NSTextField>,
    indicator: Retained<NSImageView>,
}

impl Header {
    /// Acquire the header view and every composed subview. The Cell Mesh
    /// symbol is marked as a template image so its `labelColor` tint follows
    /// the light/dark appearance; without template marking the tint is ignored.
    fn acquire(mtm: MainThreadMarker) -> Result<Self, Failure> {
        let view = NSView::initWithFrame(
            NSView::alloc(mtm),
            NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(MENU_WIDTH, HEADER_HEIGHT),
            ),
        );
        let logo = NSImageView::initWithFrame(
            NSImageView::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(LOGO_SIDE, LOGO_SIDE)),
        );
        let symbol = Artwork {
            bytes: MENU_SYMBOL,
            side: LOGO_SIDE,
        }
        .decode()?;
        symbol.setTemplate(true);
        logo.setImage(Some(&symbol));
        logo.setFrameOrigin(NSPoint::new(14.0, 14.0));
        let title = NSTextField::labelWithString(&NSString::from_str("Aestra server"), mtm);
        title.setFrameOrigin(NSPoint::new(64.0, 34.0));
        title.setFrameSize(NSSize::new(MENU_WIDTH - 72.0, ROW_HEIGHT));
        let indicator = NSImageView::initWithFrame(
            NSImageView::alloc(mtm),
            NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(INDICATOR_SIDE, INDICATOR_SIDE),
            ),
        );
        let dot = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str("circle.fill"),
            Some(&NSString::from_str("Aestra server status")),
        );
        if let Some(dot) = &dot {
            dot.setSize(NSSize::new(INDICATOR_SIDE, INDICATOR_SIDE));
        }
        indicator.setImage(dot.as_deref());
        indicator.setFrameOrigin(NSPoint::new(66.0, 16.0));
        indicator.setContentTintColor(Some(&NSColor::systemGrayColor()));
        let status = NSTextField::labelWithString(&NSString::from_str("Unknown"), mtm);
        status.setFrameOrigin(NSPoint::new(84.0, 10.0));
        status.setFrameSize(NSSize::new(MENU_WIDTH - 92.0, ROW_HEIGHT));
        view.addSubview(&logo);
        view.addSubview(&title);
        view.addSubview(&indicator);
        view.addSubview(&status);
        Ok(Self {
            view,
            logo,
            status,
            indicator,
        })
    }

    /// Show one status line with its indicator tint; the template symbol
    /// follows the appearance's label color.
    fn show(&self, status: &str, tint: &NSColor) {
        self.status.setStringValue(&NSString::from_str(status));
        self.indicator.setContentTintColor(Some(tint));
        self.logo.setContentTintColor(Some(&NSColor::labelColor()));
    }

    /// Wrap the header view in a menu item.
    fn item(&self, mtm: MainThreadMarker) -> Retained<NSMenuItem> {
        let item = NSMenuItem::new(mtm);
        item.setView(Some(&self.view));
        item
    }
}

/// The single menu row carrying the observed server version.
struct VersionRow {
    view: Retained<NSView>,
    label: Retained<NSTextField>,
}

impl VersionRow {
    /// Acquire the row view and its version label.
    fn acquire(mtm: MainThreadMarker) -> Self {
        let view = NSView::initWithFrame(
            NSView::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(MENU_WIDTH, ROW_HEIGHT)),
        );
        let label = NSTextField::labelWithString(&NSString::from_str("Version unavailable"), mtm);
        label.setFrameOrigin(NSPoint::new(16.0, 0.0));
        label.setFrameSize(NSSize::new(MENU_WIDTH - 24.0, ROW_HEIGHT - 2.0));
        view.addSubview(&label);
        Self { view, label }
    }

    /// Show one version line.
    fn show(&self, version: &str) {
        self.label.setStringValue(&NSString::from_str(version));
    }

    /// Wrap the row view in a menu item.
    fn item(&self, mtm: MainThreadMarker) -> Retained<NSMenuItem> {
        let item = NSMenuItem::new(mtm);
        item.setView(Some(&self.view));
        item
    }
}

/// The worker-side presentation boundary: each observation crosses to the
/// main queue inside an `Arc<MainThreadBound<Presentation>>`, so the UI is
/// reachable only through a fresh `MainThreadMarker`.
struct MainQueueDelivery {
    presentation: Arc<MainThreadBound<Presentation>>,
}

impl MainQueueDelivery {
    fn new(presentation: Arc<MainThreadBound<Presentation>>) -> Self {
        Self { presentation }
    }
}

impl Present for MainQueueDelivery {
    fn present(&self, observation: &Observation) {
        let presentation = Arc::clone(&self.presentation);
        let observation = observation.clone();
        DispatchQueue::main().exec_async(move || {
            if let Some(mtm) = MainThreadMarker::new() {
                presentation.get(mtm).present(mtm, &observation);
            }
        });
    }
}
