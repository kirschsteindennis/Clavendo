use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

use browser_link::{
    entry_matches_page, tokens_equal, write_bridge_info, BridgeInfo, Envelope, ErrorCode, Match,
    Request, Response,
};
use tauri::{AppHandle, Manager};
use uuid::Uuid;
use vault_core::crypto::random_bytes;

use crate::state::AppState;

const MAX_REQUEST_BYTES: u64 = 16 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(5);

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
    stream::set_read_timeout(Some(IO_TIMEOUT))?;
    stream::set_write_timeout(Some(IO_TIMEOUT))?;

    // Maximum 16kb read, so no one can fill the memory
    let mut line = String::new();
    BufReader::new(stream::try_clone()?.take(MAX_REQUEST_BYTES)).read_line(&mut line)?;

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

fn answer(app: &AppHandle, request: Request) -> Response {
    let state = app.state::<AppState>();
    let guard = match state.vault.lock() {
        Ok(g) => g,
        Err(_) => return Response::error(ErrorCode::Internal, "Internal Error"),
    };

    let response = match request {
        Request::Status => Response::Status {
            locked: guard.is_none(),
        },

        Request::Search { url } => match guard.as_ref() {
            None => locked(),
            Some(vault) => Response::Matches {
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
        },

        Request::GetCredentials { id, url } => match (guard.as_ref(), Uuid::parse_str(&id)) {
            (None, _) => locked(),
            (_, Err(_)) => Response::error(ErrorCode::BadRequest, "Invalid Entry ID"),
            (Some(vault), Ok(id)) => {
                // The domain will be validated AGAIN, not only while searching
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