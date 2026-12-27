//! Secure text input is owned by the operating system. No renderer request or reply carries a key.
use tauri::WebviewWindow;
use zeroize::Zeroizing;

pub(super) async fn ask(
    window: &WebviewWindow,
    prompt: &'static str,
) -> Result<Option<Zeroizing<String>>, ()> {
    let (send, receive) = tokio::sync::oneshot::channel();
    let parent = window.clone();
    window
        .run_on_main_thread(move || {
            let _ = send.send(input(&parent, prompt));
        })
        .map_err(|_| ())?;
    receive.await.map_err(|_| ())?
}

#[cfg(target_os = "macos")]
fn input(_: &WebviewWindow, prompt: &str) -> Result<Option<Zeroizing<String>>, ()> {
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSSecureTextField};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

    let main = MainThreadMarker::new().ok_or(())?;
    let field = NSSecureTextField::initWithFrame(
        NSSecureTextField::alloc(main),
        NSRect::new(NSPoint::new(0., 0.), NSSize::new(360., 26.)),
    );
    let alert = NSAlert::new(main);
    alert.setMessageText(&NSString::from_str("Bittery"));
    alert.setInformativeText(&NSString::from_str(prompt));
    alert.setAccessoryView(Some(&field));
    alert.window().setInitialFirstResponder(Some(&field));
    alert.addButtonWithTitle(&NSString::from_str("OK"));
    alert.addButtonWithTitle(&NSString::from_str(message!("cancel")));
    let key = (alert.runModal() == NSAlertFirstButtonReturn)
        .then(|| Zeroizing::new(field.stringValue().to_string()));
    field.setStringValue(&NSString::from_str(""));
    Ok(key)
}

#[cfg(target_os = "linux")]
fn input(window: &WebviewWindow, prompt: &str) -> Result<Option<Zeroizing<String>>, ()> {
    use gtk::{prelude::*, Dialog, DialogFlags, Entry, InputPurpose, Label, ResponseType};
    let parent = window.gtk_window().map_err(|_| ())?;
    let dialog = Dialog::with_buttons(
        Some("Bittery"),
        Some(&parent),
        DialogFlags::MODAL | DialogFlags::DESTROY_WITH_PARENT,
        &[
            (message!("cancel"), ResponseType::Cancel),
            ("OK", ResponseType::Ok),
        ],
    );
    let content = dialog.content_area();
    content.set_border_width(18);
    content.set_spacing(12);
    let label = Label::new(Some(prompt));
    label.set_line_wrap(true);
    label.set_max_width_chars(48);
    content.add(&label);
    let field = Entry::new();
    field.set_visibility(false);
    field.set_input_purpose(InputPurpose::Password);
    field.set_activates_default(true);
    content.add(&field);
    dialog.set_default_response(ResponseType::Ok);
    dialog.show_all();
    field.grab_focus();
    let key = (dialog.run() == ResponseType::Ok).then(|| Zeroizing::new(field.text().to_string()));
    field.set_text("");
    dialog.close();
    Ok(key)
}

#[cfg(windows)]
fn input(window: &WebviewWindow, prompt: &str) -> Result<Option<Zeroizing<String>>, ()> {
    use windows_sys::Win32::{
        Foundation::{ERROR_CANCELLED, ERROR_SUCCESS},
        Security::Credentials::*,
    };
    let wide = |value: &str| value.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = wide("Bittery");
    let message = wide(prompt);
    let mut name = wide(message!("backup_key"));
    name.resize(514, 0);
    let mut password = Zeroizing::new([0u16; 256]);
    let info = CREDUI_INFOW {
        cbSize: std::mem::size_of::<CREDUI_INFOW>() as u32,
        hwndParent: window.hwnd().map_err(|_| ())?.0,
        pszMessageText: message.as_ptr(),
        pszCaptionText: title.as_ptr(),
        ..Default::default()
    };
    // SAFETY: the owner window and nul-terminated labels live for the modal call.
    // The writable UTF-16 buffers have exactly the capacities supplied to the API.
    let result = unsafe {
        CredUIPromptForCredentialsW(
            &info,
            title.as_ptr(),
            std::ptr::null(),
            0,
            name.as_mut_ptr(),
            name.len() as u32,
            password.as_mut_ptr(),
            password.len() as u32,
            std::ptr::null_mut(),
            CREDUI_FLAGS_GENERIC_CREDENTIALS
                | CREDUI_FLAGS_ALWAYS_SHOW_UI
                | CREDUI_FLAGS_DO_NOT_PERSIST
                | CREDUI_FLAGS_KEEP_USERNAME,
        )
    };
    match result {
        ERROR_CANCELLED => Ok(None),
        ERROR_SUCCESS => {
            let count = password.iter().position(|ch| *ch == 0).ok_or(())?;
            Ok(Some(Zeroizing::new(
                String::from_utf16(&password[..count]).map_err(|_| ())?,
            )))
        }
        _ => Err(()),
    }
}
