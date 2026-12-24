use std::{
    cell::RefCell,
    sync::atomic::{AtomicI64, Ordering},
};

use gtk::{gdk, prelude::*, TargetEntry, TargetFlags};
use tauri::WebviewWindow;
use zeroize::Zeroizing;

/// Clipboard managers that know this keep the value out of their history.
const HINT: &str = "x-kde-passwordManagerHint";
const TEXT: [&str; 5] = [
    "UTF8_STRING",
    "text/plain;charset=utf-8",
    "text/plain",
    "STRING",
    "TEXT",
];

/// Linux has no number of changes. This counts how often Bittery has lost the clipboard.
static CHANGES: AtomicI64 = AtomicI64::new(0);

thread_local! {
    /// The secret that Bittery hands out while it owns the clipboard. GTK runs on one thread.
    static OFFERED: RefCell<Zeroizing<String>> = RefCell::default();
}

/// GTK drops this as soon as something else is copied, here or in another app.
struct Ownership;

impl Drop for Ownership {
    fn drop(&mut self) {
        CHANGES.fetch_add(1, Ordering::Relaxed);
    }
}

#[derive(Clone)]
pub(super) struct Clipboard;

impl Clipboard {
    pub(super) fn general(_window: &WebviewWindow) -> Result<Self, String> {
        Ok(Self)
    }

    pub(super) fn write(&self, text: &str, is_secret: bool) -> Result<i64, String> {
        let clipboard = gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD);
        if is_secret {
            OFFERED.set(Zeroizing::new(text.to_owned()));
            let targets = TEXT
                .iter()
                .chain([&HINT])
                .map(|name| TargetEntry::new(name, TargetFlags::empty(), 0))
                .collect::<Vec<_>>();
            let ownership = Ownership;
            let is_ours = clipboard.set_with_data(&targets, move |_, selection, _| {
                let _ = &ownership;
                let target = selection.target();
                if target.name() == HINT {
                    selection.set(&target, 8, b"secret");
                } else {
                    OFFERED.with_borrow(|text| selection.set_text(text));
                }
            });
            if !is_ours {
                return Err("The clipboard refused the text".into());
            }
        } else {
            clipboard.set_text(text);
        }
        Ok(CHANGES.load(Ordering::Relaxed))
    }

    pub(super) fn clear(&self, change: i64) {
        if CHANGES.load(Ordering::Relaxed) != change {
            return;
        }
        // From now on Bittery hands out nothing. This also works while another app has the focus.
        OFFERED.take();
        // GNOME keeps a copy and brings it back when the owner goes. Only a new copy makes it
        // forget, and on Wayland it takes one only from the app that has the focus.
        let has_focus = gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk::Window>().ok())
            .any(|window| window.is_active());
        if has_focus {
            gtk::Clipboard::get(&gdk::SELECTION_CLIPBOARD).set_text("");
            if let Some(display) = gdk::Display::default() {
                display.sync();
            }
        }
    }
}
