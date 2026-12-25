//! Answers the debugger's page over HTTP.

use std::{
    io,
    net::SocketAddr,
    sync::{Mutex, PoisonError},
};

use perihelion_debugger::{Answer, Outcome, PAGE, Session};
use tiny_http::{Header, Method, Request, Response, Server};

pub const HTML: &str = "text/html; charset=utf-8";
pub const JSON: &str = "application/json";
const TEXT: &str = "text/plain; charset=utf-8";

pub type Reply = Response<io::Cursor<Vec<u8>>>;

/// Serves the debugger's page and answers its requests, until the process ends.
pub fn serve(session: &Mutex<Session>, address: SocketAddr) -> io::Result<()> {
    listen(address, |request| answer(session, request))
}

/// Replies to every request at an address, until the process ends.
pub fn listen(
    address: SocketAddr,
    mut answer: impl FnMut(&mut Request) -> Reply,
) -> io::Result<()> {
    let server = Server::http(address).map_err(io::Error::other)?;

    for mut request in server.incoming_requests() {
        let reply = answer(&mut request);
        // The page may have gone away, which does not concern the game.
        let _ = request.respond(reply);
    }

    Ok(())
}

/// Works out the reply to a request.
///
/// The game stands still while the session is locked, so nothing waits for the page meanwhile.
fn answer(session: &Mutex<Session>, request: &mut Request) -> Reply {
    let question = match request.method() {
        Method::Get if request.url() == "/" => return reply(HTML, PAGE),
        Method::Get => None,
        Method::Post => match read(request) {
            Ok(question) => Some(question),
            Err(reply) => return reply,
        },
        _ => return error(405, "only GET and POST are possible"),
    };

    let mut session = session.lock().unwrap_or_else(PoisonError::into_inner);
    let Answer { outcome, body } = session.answer(request.url(), question.as_deref());
    match outcome {
        Outcome::Json => reply(JSON, body),
        Outcome::Text => reply(TEXT, body),
        Outcome::Refused => error(400, &body),
        Outcome::Unknown => error(404, &body),
    }
}

/// Reads the JSON that the page has sent, or returns the reply that says why it cannot be used.
pub fn read(request: &mut Request) -> Result<String, Reply> {
    // Browsers ask before they send this type for a page of another site.
    let trusted = request
        .headers()
        .iter()
        .any(|header| header.field.equiv("Content-Type") && header.value.as_str() == JSON);
    if !trusted {
        return Err(error(415, "expected JSON"));
    }

    let mut body = String::new();
    let read = request.as_reader().read_to_string(&mut body);
    read.map_err(|problem| error(400, &problem.to_string()))?;
    Ok(body)
}

pub fn error(status: u16, message: &str) -> Reply {
    reply(TEXT, message).with_status_code(status)
}

pub fn reply(kind: &str, body: impl Into<Vec<u8>>) -> Reply {
    let response = Response::from_data(body);

    match Header::from_bytes("Content-Type", kind) {
        Ok(header) => response.with_header(header),
        Err(()) => response,
    }
}
