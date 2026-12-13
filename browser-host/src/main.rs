mod install;

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use browser_link::{read_bridge_info, Envelope, ErrorCode, Request, Response};

const MAX_MESSAGE_BYTES: usize = 1024 * 1024; // 1 MB
const TIMEOUT: Duration = Duration::from_secs(5);

// === Native Messaging Format ===
// Every Message: 4 Bytes Length (Byte-Order of the System), after that JSON

/// 'Ok(None)' means: The Browser has closed the connection
fn read_message(input: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut len_buf = [0u8; 4];
    match input.read_exact(&mut len_buf) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u32::from_ne_bytes(len_buf) as usize;
    if len > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Message too big"));
    }
    let mut body = vec![0u8; len];
    input.read_exact(&mut body)?;
    Ok(Some(body))
}

fn write_message(output: &mut impl Write, body: &[u8]) -> io::Result<()> {
    output.write_all(&(body.len() as u32).to_ne_bytes())?;
    output.write_all(body)?;
    output.flush()
}

// === Talks with the App ===

fn ask_app(request: Request) -> Response {
    let not_running = || Response::error(ErrorCode::AppNotRunning, "Clavendo isn't running.");
    let internal = || Response::error(ErrorCode::Internal, "Connection to App failed");

    let Ok(info) = read_bridge_info() else {
        return not_running();
    };
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, info.port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, TIMEOUT) else {
        return not_running();
    };
    let _ = stream.set_read_timeout(Some(TIMEOUT));
    let _ = stream.set_write_timeout(Some(TIMEOUT));

    let envelope = Envelope {
        token: info.token,
        request,
    };
    let Ok(mut line) = serde_json::to_string(&envelope) else {
        return internal();
    };
    line.push('\n');
    if stream.write_all(line.as_bytes()).is_err() {
        return internal();
    }

    let mut reply = String::new();
    let reader = (&stream).take(MAX_MESSAGE_BYTES as u64);
    if BufReader::new(reader).read_line(&mut reply).is_err() {
        return internal();
    }
    serde_json::from_str(reply.trim())
        .unwrap_or_else(|_| Response::error(ErrorCode::Internal, "Invalid Answer of the App"))
}

fn handle(body: &[u8]) -> Response {
    match serde_json::from_slice::<Request>(body) {
        Ok(request) => ask_app(request),
        Err(_) => Response::error(ErrorCode::BadRequest, "Invalid Request"),
    }
}

// === Start ===

fn run_native_messaging() -> io::Result<()> {
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    while let Some(body) = read_message(&mut stdin)? {
        let response = handle(&body);
        write_message(&mut stdout, &serde_json::to_vec(&response)?)?;
    }
    Ok(())
}

/// Development-Help: direct call in terminal with readable output
/// Passwords won't be readable this way
fn print_debug(request: Request) {
    let response = ask_app(request);
    println!("{}", serde_json::to_string_pretty(&response).unwrap_or_default());
}

fn finish(result: io::Result<()>) {
    if let Err(e) = result {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--status") => return print_debug(Request::Status),
        Some("--search") => {
            let url = args.get(1).cloned().unwrap_or_default();
            return print_debug(Request::Search { url });
        }
        Some("--install") => {
            let id = args
                .get(1)
                .map(String::as_str)
                .unwrap_or(install::DEFAULT_CHROME_ID);
            return finish(install::install(id));
        }
        Some("--uninstall") => return finish(install::unintall()),
        _ => {}
    }

    // Normal Case: The browser starts and talks over stdin/stdout.
    // Warning: On stdout nothing else than messages are allowed,
    // elsewhile the Protocol gets confused. Diagnostics listens to stderr.
    if let Err(e) = run_native_messaging() {
        eprintln!("browser-host: {e}");
        std::process::exit(1);
    }
}