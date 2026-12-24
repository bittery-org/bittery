//! "Open in the desktop app": `bittery-app:open?server=<address>`.
//!
//! Every website can start such a link. So it only waits here until the page asks for it, the page shows
//! the host, and nothing is sent or changed before the person agrees.

use crate::tauri_api::ServerLink;
use bittery_client_core::server_and_door;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, Url};

const EVENT: &str = "server-link";
/// Far more than an address needs.
const MOST_BYTES: usize = 2_048;

/// The last one counts. A second link takes the place of the first.
#[derive(Default)]
pub(crate) struct WaitingLink(Mutex<Option<ServerLink>>);

/// `None` for every link that is not exactly this one.
fn read(url: &Url) -> Option<ServerLink> {
    if url.as_str().len() > MOST_BYTES || url.scheme() != "bittery-app" || url.path() != "open" {
        return None;
    }
    let mut fields = url.query_pairs();
    let (name, address) = fields.next()?;
    if name != "server" || fields.next().is_some() || url.fragment().is_some() {
        return None;
    }
    // Plain HTTP to another computer needs a yes of its own, which a link cannot give.
    let (server, door) = server_and_door(&address, false).ok()?;
    let base = server.as_str().trim_end_matches('/');
    Some(ServerLink {
        // The parser of the address writes a host in ASCII.
        host: match server.port() {
            Some(port) => format!("{}:{port}", server.host_str()?),
            None => server.host_str()?.to_owned(),
        },
        address: match door {
            Some((_, secret)) => format!("{base}/open#{}", &*secret),
            None => base.to_owned(),
        },
    })
}

pub(crate) fn receive(app: &AppHandle, urls: &[Url]) {
    let Some(link) = urls.iter().rev().find_map(read) else {
        return;
    };
    *app.state::<WaitingLink>().0.lock().expect("link lock") = Some(link);
    // The page may not be there yet. It asks when it starts.
    let _ = app.emit(EVENT, ());
}

/// Hands the link to the page, once.
#[tauri::command]
pub(crate) fn take_server_link(waiting: State<'_, WaitingLink>) -> Option<ServerLink> {
    waiting.0.lock().expect("link lock").take()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "k7qm-x2pd-9rtw-h4vz-c3nb";

    fn link(text: &str) -> Option<ServerLink> {
        read(&Url::parse(text).unwrap())
    }

    #[test]
    fn a_link_names_a_server_and_its_host_in_ascii() {
        let read = link(&format!(
            "bittery-app:open?server=https%3A%2F%2Fbittery.example.com%2Fopen%23{SECRET}"
        ))
        .unwrap();
        assert_eq!(read.host, "bittery.example.com");
        assert_eq!(
            read.address,
            format!("https://bittery.example.com/open#{SECRET}")
        );
        // A Cyrillic letter that looks like a Latin one.
        let false_friend =
            link("bittery-app:open?server=https://b%D1%96ttery.example.com").unwrap();
        assert_eq!(false_friend.host, "xn--bttery-pvf.example.com".to_owned());
        let port = link("bittery-app:open?server=https://bittery.example.com:8443/x").unwrap();
        assert_eq!(port.host, "bittery.example.com:8443");
    }

    #[test]
    fn everything_else_is_no_link() {
        for wrong in [
            "bittery-app:open",
            "bittery-app:delete?server=https://bittery.example.com",
            "bittery-app://open?server=https://bittery.example.com",
            "bittery-app:open?server=https://bittery.example.com&server=https://evil.example",
            "bittery-app:open?server=https://bittery.example.com&secretKey=A3",
            "bittery-app:open?server=http://bittery.example.com",
            "bittery-app:open?server=file:///etc/passwd",
            "bittery-app:open?server=https://bittery.example.com%40evil.example",
            "bittery-app:open?server=javascript:alert(1)",
            "bittery:open?server=https://bittery.example.com",
            "https://bittery.example.com/open",
        ] {
            assert!(link(wrong).is_none(), "{wrong}");
        }
    }
}
