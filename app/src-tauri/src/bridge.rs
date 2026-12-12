use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

use browser_link::{
    entry_matches_page, page_host, tokens_equal, write_bridge_info, BridgeInfo, Envelope, ErrorCode, Match,
    Request, Response,
};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;
use vault_core::crypto::random_bytes;

use crate::state::AppState;

const MAX_REQUEST_BYTES: u64 = 16 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(5);
/// So long we wait for a response of the user
const PENDING_TTL: Duration = Duration::from_secs(120);

/// 32 Random Bytes of the OS as 64 Hex-Characters
fn new_token() -> String {
    random_bytes::<32>()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Starts the Server. It only listens to 127.0.0.1 (not reachable in network).
/// The port will be chosen by OS
pub fn start(app: AppHandle) -> std::io::Result<()> {
    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
    let port = listener.local_addr()?.port();
    let token = new_token();
    write_bridge_info(&BridgeInfo {
        port,
        token: token.clone(),
    })?;

    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let app = app.clone();
            let token = token.clone();
            std::thread::spawn(move || {
                if let Err(e) = handle_connection(stream, &app, &token) {
                    eprintln!("Browser Connection: {e}");
                }
            });
        }
    });
    Ok(())
}

/// A connection = one line Request, one line response
fn handle_connection(mut stream: TcpStream, app: &AppHandle, token: &str) -> std::io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;

    // Maximum 16kb read, so no one can fill the memory
    let mut line = String::new();
    BufReader::new(stream.try_clone()?.take(MAX_REQUEST_BYTES)).read_line(&mut line)?;

    let response = match serde_json::from_str::<Envelope>(line.trim()) {
        Err(_) => Response::error(ErrorCode::BadRequest, "Invalid Request"),
        Ok(envelope) if !tokens_equal(&envelope.token, token) => {
            Response::error(ErrorCode::Unauthorized, "Not authorized")
        }
        Ok(envelope) => answer(app, envelope.request),
    };

    let mut out = serde_json::to_string(&response)?;
    out.push('\n');
    stream.write_all(out.as_bytes())?;
    stream.flush()
}

fn locked() -> Response {
    Response::error(ErrorCode::Locked, "The Vault is locked")
}

/// Checks, if for this website there already is an allowed state
/// 'None' = allowed, 'Some(answer)' = rejected. If in doubt, reject
fn gate(app: &AppHandle, state: &AppState, host: &str) -> Option<Response> {
    let Ok(mut b) = state.browser.lock() else {
        return Some(Response::error(ErrorCode::Internal, "Internal Error"));
    };
    let now = Instant::now();
    b.approved.retain(|_, until| *until > now);
    b.denied.retain(|_, until| *until > now);

    if b.approved.contains_key(host) {
        return None;
    }
    if b.denied.contains_key(host) {
        return Some(Response::error(
            ErrorCode::Denied,
            "Der Zugriff wurde abgelehnt. Versuche es in einer Minute erneut.",
        ));
    }

    // Just ONE Dialog at the same time. A timed out Request doesn't count anymore
    let expired = matches!(&b.pending, Some((_, since)) if since.elapsed() > PENDING_TTL);
    let ask = b.pending.is_none() || expired;
    if ask {
        b.pending = Some((host.to_owned(), now));
    }
    drop(b);

    if ask {
        let _ = app.emit("browser-approval", host);
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
    Some(Response::error(
        ErrorCode::ApprovalRequired,
        "Please confirm the Access in Clavendo.",
    ))
}

fn answer(app: &AppHandle, request: Request) -> Response {
    let state = app.state::<AppState>();

    // Layer 1: Main Switch
    let enabled = state
        .settings
        .lock()
        .map(|s| s.browser_integration)
        .unwrap_or(false);
    if !enabled {
        return Response::error(
            ErrorCode::Disabled,
            "The Browser Integration is disabled in Clavendo",
        );
    }

    let guard = match state.vault.lock() {
        Ok(g) => g,
        Err(_) => return Response::error(ErrorCode::Internal, "Internal Error"),
    };

    let url = match &request {
        Request::Search { url } => url,
        Request::GetCredentials { url, .. } => url,
        Request::Status => {
            return Response::Status {
                locked: guard.is_none(),
            }
        }
    };

    let Some(vault) = guard.as_ref() else {
        return locked();
    };
    let Some(host) = page_host(url) else {
        return Response::error(ErrorCode::BadRequest, "This site is not allowed.");
    };

    // Layer 2: Approval for exactly this website
    if let Some(blocked) = gate(app, &state, &host) {
        return blocked;
    }

    let response = match request {
        Request::Status => Response::error(ErrorCode::BadRequest, "Invalid Request"),

        Request::Search { url } => Response::Matches {
            entries: vault
                .entries()
                .iter()
                .filter(|e| entry_matches_page(&e.urls, &url))
                .map(|e| Match {
                    id: e.id.to_string(),
                    title: e.title.clone(),
                    username: e.username.clone(),
                })
                .collect(),
        },

        Request::GetCredentials { id, url } => match Uuid::parse_str(&id) {
            Err(_) => Response::error(ErrorCode::BadRequest, "Invalid Entry-ID"),
            Ok(id) => {
                // The Domain will be checked here again, not only at search
                match vault
                    .entries()
                    .iter()
                    .find(|e| e.id == id && entry_matches_page(&e.urls, &url))
                {
                    Some(e) => Response::Credentials {
                        username: e.username.clone(),
                        password: e.password.clone(),
                    },
                    None => Response::error(
                        ErrorCode::NotFound,
                        "No matching entry for this site",
                    ),
                }
            }
        },
    };

    response
}