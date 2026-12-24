use std::{ptr::null_mut, thread::sleep, time::Duration};

use tauri::WebviewWindow;
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{GlobalFree, HWND},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, GetClipboardOwner, GetClipboardSequenceNumber,
                OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
            },
            Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
            Ole::CF_UNICODETEXT,
        },
    },
};

/// The window that owns what Bittery copies. A number, because a handle may not move between threads.
#[derive(Clone)]
pub(super) struct Clipboard(isize);

/// Only one program at a time can have it open. Dropping this closes it.
struct OpenedClipboard;

impl OpenedClipboard {
    fn open(owner: HWND) -> Result<Self, String> {
        for _ in 0..10 {
            // SAFETY: `owner` is a window of this app or null.
            if unsafe { OpenClipboard(owner) } != 0 {
                return Ok(Self);
            }
            sleep(Duration::from_millis(10));
        }
        Err("Another program keeps the clipboard open".into())
    }

    fn set(&self, format: u32, content: &[u16]) -> Result<(), String> {
        // SAFETY: the memory is as long as the content and unlocked before Windows takes it over.
        // Windows owns it only if the call succeeds.
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, size_of_val(content));
            let target = GlobalLock(memory).cast::<u16>();
            if target.is_null() {
                GlobalFree(memory);
                return Err("No memory for the clipboard".into());
            }
            target.copy_from_nonoverlapping(content.as_ptr(), content.len());
            GlobalUnlock(memory);
            if SetClipboardData(format, memory).is_null() {
                GlobalFree(memory);
                return Err("The clipboard refused the text".into());
            }
        }
        Ok(())
    }
}

impl Drop for OpenedClipboard {
    fn drop(&mut self) {
        // SAFETY: this value exists only while the clipboard is open.
        unsafe { CloseClipboard() };
    }
}

impl Clipboard {
    pub(super) fn general(window: &WebviewWindow) -> Result<Self, String> {
        let handle = window.hwnd().map_err(|error| error.to_string())?;
        Ok(Self(handle.0 as isize))
    }

    pub(super) fn write(&self, text: &str, is_secret: bool) -> Result<i64, String> {
        let window = self.0 as HWND;
        let clipboard = OpenedClipboard::open(window)?;
        // SAFETY: the clipboard is open.
        if unsafe { EmptyClipboard() } == 0 {
            return Err("The clipboard could not be emptied".into());
        }
        if is_secret {
            // Any content in this format keeps all of it out of the history and the cloud.
            // SAFETY: the name is a constant that ends with zero.
            let excluded = unsafe {
                RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"))
            };
            clipboard.set(excluded, &[0])?;
        }
        let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
        clipboard.set(CF_UNICODETEXT.into(), &text)?;
        drop(clipboard);

        // SAFETY: both only ask. The number is read first, so it belongs to this copy if the
        // clipboard still does. Windows does not say whether closing counts as a change.
        let (change, owner) = unsafe { (GetClipboardSequenceNumber(), GetClipboardOwner()) };
        // Somebody else was faster, and no copy has the number 0.
        Ok(if owner == window { change.into() } else { 0 })
    }

    pub(super) fn clear(&self, change: i64) {
        // Without an owner, because the window may be gone when the app quits.
        let Ok(_clipboard) = OpenedClipboard::open(null_mut()) else {
            return;
        };
        // SAFETY: the clipboard is open, so nobody can copy between the question and the clear.
        unsafe {
            if i64::from(GetClipboardSequenceNumber()) == change {
                EmptyClipboard();
            }
        }
    }
}
