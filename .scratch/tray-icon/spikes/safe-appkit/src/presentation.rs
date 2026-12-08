//! The owned main-thread presentation: one status item, its custom menu,
//! and the live mutation of its labels, logo, and status indicator.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSColor, NSImage, NSImageView, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem,
    NSTextField, NSVariableStatusItemLength, NSView,
};
use objc2_foundation::{NSSize, NSString};

use crate::watchdog::Observation;

const MENU_WIDTH: f64 = 240.0;
const HEADER_HEIGHT: f64 = 64.0;
const ROW_HEIGHT: f64 = 24.0;

pub trait Present {
    fn present(&self, mtm: MainThreadMarker, observation: &Observation);
}

pub struct Presentation {
    item: Retained<NSStatusItem>,
    status: Retained<NSTextField>,
    version: Retained<NSTextField>,
    logo: Retained<NSImageView>,
    indicator: Retained<NSImageView>,
}

impl Presentation {
    /// Explicit behavior: acquires the native status item, menu, and views.
    pub fn acquire(mtm: MainThreadMarker) -> Self {
        let header = NSView::initWithFrame(
            NSView::alloc(mtm),
            objc2_foundation::NSRect::new(
                objc2_foundation::NSPoint::new(0.0, 0.0),
                NSSize::new(MENU_WIDTH, HEADER_HEIGHT),
            ),
        );
        let logo = Self::symbol(mtm, "square.grid.2x2", 36.0);
        logo.setFrameOrigin(objc2_foundation::NSPoint::new(14.0, 14.0));
        let title = Self::label(mtm, "sls server", 64.0, 34.0);
        let indicator = Self::symbol(mtm, "circle.fill", 12.0);
        indicator.setFrameOrigin(objc2_foundation::NSPoint::new(66.0, 16.0));
        indicator.setContentTintColor(Some(&NSColor::systemGrayColor()));
        let status = Self::label(mtm, "Starting…", 84.0, 10.0);
        header.addSubview(&logo);
        header.addSubview(&title);
        header.addSubview(&indicator);
        header.addSubview(&status);

        let version_row = NSView::initWithFrame(
            NSView::alloc(mtm),
            objc2_foundation::NSRect::new(
                objc2_foundation::NSPoint::new(0.0, 0.0),
                NSSize::new(MENU_WIDTH, ROW_HEIGHT),
            ),
        );
        let version = Self::label(mtm, "Version unavailable", 16.0, 2.0);
        version_row.addSubview(&version);

        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        menu.addItem(&Self::row(mtm, &header));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&Self::row(mtm, &version_row));

        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        if let Some(button) = item.button(mtm) {
            button.setTitle(&NSString::from_str("SLS"));
        }
        item.setMenu(Some(&menu));
        Self {
            item,
            status,
            version,
            logo,
            indicator,
        }
    }

    fn label(mtm: MainThreadMarker, text: &str, x: f64, y: f64) -> Retained<NSTextField> {
        let label = NSTextField::labelWithString(&NSString::from_str(text), mtm);
        label.setFrameOrigin(objc2_foundation::NSPoint::new(x, y));
        label.setFrameSize(NSSize::new(MENU_WIDTH - x - 8.0, ROW_HEIGHT));
        label
    }

    fn symbol(mtm: MainThreadMarker, name: &str, side: f64) -> Retained<NSImageView> {
        let view = NSImageView::initWithFrame(
            NSImageView::alloc(mtm),
            objc2_foundation::NSRect::new(
                objc2_foundation::NSPoint::new(0.0, 0.0),
                NSSize::new(side, side),
            ),
        );
        let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str(name),
            Some(&NSString::from_str("SLS status")),
        );
        view.setImage(image.as_deref());
        view
    }

    fn row(mtm: MainThreadMarker, view: &NSView) -> Retained<NSMenuItem> {
        let item = NSMenuItem::new(mtm);
        item.setView(Some(view));
        item
    }

    fn show(&self, status: &str, version: &str, tint: &NSColor) {
        self.status.setStringValue(&NSString::from_str(status));
        self.version.setStringValue(&NSString::from_str(version));
        self.indicator.setContentTintColor(Some(tint));
        self.logo.setContentTintColor(Some(&NSColor::labelColor()));
    }
}

impl Present for Presentation {
    fn present(&self, mtm: MainThreadMarker, observation: &Observation) {
        match observation {
            Observation::Running { version } => {
                self.show(
                    "Running",
                    &format!("Version {version}"),
                    &NSColor::systemGreenColor(),
                );
            }
            Observation::Unknown { reason } => {
                eprintln!("status observation failed: {reason}");
                self.show(
                    "Unknown",
                    "Version unavailable",
                    &NSColor::systemGrayColor(),
                );
            }
            Observation::Stopped => {
                NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
                NSApplication::sharedApplication(mtm).stop(None);
            }
        }
    }
}
