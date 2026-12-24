//! Tells the page when nobody can see it: the Mac falls asleep, or its screen goes dark or is locked.
//!
//! The page covers itself then, while the system still lets it draw. After the return it shows
//! something again only when Core has looked at the clock. Without this the last picture of an open
//! Item would stand there for a moment.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSWorkspace, NSWorkspaceDidWakeNotification, NSWorkspaceScreensDidSleepNotification,
    NSWorkspaceScreensDidWakeNotification, NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{NSDistributedNotificationCenter, NSNotificationCenter, NSString};
use tauri::{AppHandle, Emitter, Runtime};

/// The page listens for it. The payload says whether somebody is away.
const AWAY: &str = "away";

pub(crate) fn watch<R: Runtime>(app: &AppHandle<R>) {
    let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: AppKit sets these constants before any of our code runs.
    let of_workspace = unsafe {
        [
            (NSWorkspaceWillSleepNotification, true),
            (NSWorkspaceScreensDidSleepNotification, true),
            (NSWorkspaceDidWakeNotification, false),
            (NSWorkspaceScreensDidWakeNotification, false),
        ]
    };
    for (name, is_away) in of_workspace {
        tell(app, &workspace, name, is_away);
    }
    // The only sign of a locked screen. Apple does not document it, and has kept it for many years.
    let everywhere = Retained::into_super(NSDistributedNotificationCenter::defaultCenter());
    for (name, is_away) in [
        ("com.apple.screenIsLocked", true),
        ("com.apple.screenIsUnlocked", false),
    ] {
        tell(app, &everywhere, &NSString::from_str(name), is_away);
    }
}

fn tell<R: Runtime>(
    app: &AppHandle<R>,
    center: &NSNotificationCenter,
    name: &NSString,
    is_away: bool,
) {
    let app = app.clone();
    let block = RcBlock::new(move |_| {
        let _ = app.emit_to("main", AWAY, is_away);
    });
    // SAFETY: the block takes the notification it gets and keeps nothing of it. Without a queue it
    // runs where the notification is posted, and an app handle works on every thread.
    let observer = unsafe {
        center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block)
    };
    // It listens for as long as the app runs.
    std::mem::forget(observer);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use tauri::{Listener, Manager};

    #[test]
    fn the_page_hears_when_the_mac_sleeps_and_wakes() {
        let app = tauri::test::mock_app();
        let page = tauri::WebviewWindowBuilder::new(&app, "main", Default::default());
        let page = page.build().unwrap();
        let (said, heard) = mpsc::channel();
        page.listen(AWAY, move |event| {
            said.send(event.payload().to_owned()).unwrap();
        });
        watch(app.app_handle());
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        // SAFETY: as above, and nobody reads an object from these.
        unsafe {
            center.postNotificationName_object(NSWorkspaceWillSleepNotification, None);
            center.postNotificationName_object(NSWorkspaceDidWakeNotification, None);
        }
        assert_eq!(heard.try_iter().collect::<Vec<_>>(), ["true", "false"]);
    }
}
