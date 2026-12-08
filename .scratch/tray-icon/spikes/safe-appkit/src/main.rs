//! Mechanical entry-point adapter: parse the port, own the main-thread
//! presentation, start the worker, run the application, and release the
//! presentation on the main thread after the verified-stop shutdown.

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("safe-appkit-spike runs only on macOS");
}

#[cfg(target_os = "macos")]
fn main() {
    if let Err(reason) = app::run() {
        eprintln!("safe-appkit-spike: {reason}");
        std::process::exit(1);
    }
}

#[cfg(target_os = "macos")]
mod app {
    use std::env;
    use std::sync::Arc;
    use std::thread;

    use dispatch2::MainThreadBound;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use safe_appkit_spike::{
        LoopbackObservation, MainQueueDelivery, Presentation, Watch, Watchdog,
    };

    pub fn run() -> Result<(), String> {
        let port = env::args()
            .nth(1)
            .and_then(|argument| argument.parse::<u16>().ok())
            .ok_or_else(|| "usage: safe-appkit-spike <loopback SLS server port>".to_owned())?;
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| "the spike must start on the main thread".to_owned())?;
        let application = NSApplication::sharedApplication(mtm);
        application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let presentation = Arc::new(MainThreadBound::new(Presentation::acquire(mtm), mtm));
        let watchdog = Watchdog::new(
            LoopbackObservation::new(port),
            MainQueueDelivery::new(Arc::clone(&presentation)),
        );
        let worker = thread::spawn(move || watchdog.watch());
        application.run();
        worker
            .join()
            .map_err(|_| "observation worker panicked".to_owned())?;
        Arc::into_inner(presentation)
            .ok_or_else(|| "presentation is still shared after the worker joined".to_owned())?
            .into_inner(mtm);
        Ok(())
    }
}
