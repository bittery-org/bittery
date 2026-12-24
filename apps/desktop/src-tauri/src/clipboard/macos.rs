use objc2::rc::Retained;
use objc2_app_kit::{
    NSPasteboard, NSPasteboardContentsOptions, NSPasteboardNameGeneral, NSPasteboardTypeString,
};
use objc2_foundation::{ns_string, NSString};
use tauri::WebviewWindow;

/// The convention of http://nspasteboard.org: histories skip what carries it. Only its presence counts.
const CONCEALED: &str = "org.nspasteboard.ConcealedType";

/// The name, because a pasteboard itself may not move between threads.
#[derive(Clone)]
pub(super) struct Clipboard(String);

impl Clipboard {
    pub(super) fn general(_window: &WebviewWindow) -> Result<Self, String> {
        // SAFETY: AppKit sets this constant before any of our code runs.
        Ok(Self(unsafe { NSPasteboardNameGeneral }.to_string()))
    }

    fn pasteboard(&self) -> Retained<NSPasteboard> {
        NSPasteboard::pasteboardWithName(&NSString::from_str(&self.0))
    }

    pub(super) fn write(&self, text: &str, is_secret: bool) -> Result<i64, String> {
        let pasteboard = self.pasteboard();
        let change = if is_secret {
            // Keeps it on this Mac. Otherwise it would also be on the phone.
            pasteboard
                .prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly)
        } else {
            pasteboard.clearContents()
        };
        // The mark comes first, so that nobody sees the secret without it.
        let is_marked = !is_secret
            || pasteboard.setString_forType(ns_string!(""), &NSString::from_str(CONCEALED));
        // SAFETY: as above.
        let text_type = unsafe { NSPasteboardTypeString };
        if is_marked && pasteboard.setString_forType(&NSString::from_str(text), text_type) {
            Ok(change as i64)
        } else {
            Err("The pasteboard refused the text".into())
        }
    }

    pub(super) fn clear(&self, change: i64) {
        let pasteboard = self.pasteboard();
        if pasteboard.changeCount() as i64 == change {
            pasteboard.clearContents();
        }
    }
}

/// Each test has a pasteboard of its own, so none touches what the person has copied.
#[cfg(test)]
impl Clipboard {
    pub(super) fn for_test() -> Self {
        Self(NSPasteboard::pasteboardWithUniqueName().name().to_string())
    }

    pub(super) fn text(&self) -> Option<String> {
        let text_type = unsafe { NSPasteboardTypeString };
        let text = self.pasteboard().stringForType(text_type)?;
        Some(text.to_string())
    }

    pub(super) fn is_concealed(&self) -> bool {
        let types = self.pasteboard().types();
        types.is_some_and(|types| types.iter().any(|name| name.to_string() == CONCEALED))
    }

    pub(super) fn copy_from_another_app(&self, text: &str) {
        self.write(text, false).unwrap();
    }
}
