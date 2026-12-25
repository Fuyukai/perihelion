use std::{
    io,
    net::SocketAddr,
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::{Serialize, de::DeserializeOwned};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::Session;

const PAGE: &str = include_str!("page.html");
const HTML: &str = "text/html; charset=utf-8";
const JSON: &str = "application/json";
const TEXT: &str = "text/plain; charset=utf-8";

type Reply = Response<io::Cursor<Vec<u8>>>;

/// Serves the debugger's page and answers its requests, until the process ends.
pub fn serve(session: &Mutex<Session>, address: SocketAddr) -> io::Result<()> {
    let server = Server::http(address).map_err(io::Error::other)?;

    for mut request in server.incoming_requests() {
        let reply = answer(session, &mut request);
        // The page may have gone away, which does not concern the game.
        let _ = request.respond(reply);
    }

    Ok(())
}

/// Works out the reply to a request.
///
/// The game stands still while the session is locked, so nothing waits for the page meanwhile.
fn answer(session: &Mutex<Session>, request: &mut Request) -> Reply {
    let url = request.url().to_owned();

    match (request.method(), url.as_str()) {
        (Method::Get, "/") => reply(HTML, PAGE.as_bytes().to_vec()),
        (Method::Get, "/groups") => json(&lock(session).groups().collect::<Vec<_>>()),
        (Method::Get, "/revision") => {
            let revision = lock(session).revision();
            json(&revision)
        }
        (Method::Get, path) => path
            .strip_prefix("/group/")
            .and_then(|group| group.parse().ok())
            .map_or_else(
                || error(404, "not found"),
                |group| {
                    let listing = lock(session).listing(group);
                    reply(TEXT, listing.into_bytes())
                },
            ),
        (Method::Post, "/do") => match read(request) {
            Ok(action) => {
                let view = {
                    let mut session = lock(session);
                    session.handle(action);
                    session.view()
                };
                json(&view)
            }
            Err(reply) => reply,
        },
        (Method::Post, "/state") => match read(request) {
            Ok(question) => {
                let state = lock(session).state(&question);
                json(&state)
            }
            Err(reply) => reply,
        },
        _ => error(404, "not found"),
    }
}

/// Reads what the page has sent, or returns the reply that says why it cannot be used.
fn read<Content: DeserializeOwned>(request: &mut Request) -> Result<Content, Reply> {
    // Browsers ask before they send this type for a page of another site.
    let trusted = request
        .headers()
        .iter()
        .any(|header| header.field.equiv("Content-Type") && header.value.as_str() == JSON);
    if !trusted {
        return Err(error(415, "expected JSON"));
    }

    serde_json::from_reader(request.as_reader()).map_err(|problem| error(400, &problem.to_string()))
}

fn lock(session: &Mutex<Session>) -> MutexGuard<'_, Session> {
    session.lock().unwrap_or_else(PoisonError::into_inner)
}

fn json(value: &impl Serialize) -> Reply {
    match serde_json::to_vec(value) {
        Ok(body) => reply(JSON, body),
        Err(problem) => error(500, &problem.to_string()),
    }
}

fn error(status: u16, message: &str) -> Reply {
    reply(TEXT, message.as_bytes().to_vec()).with_status_code(status)
}

fn reply(kind: &str, body: Vec<u8>) -> Reply {
    let response = Response::from_data(body);

    match Header::from_bytes("Content-Type", kind) {
        Ok(header) => response.with_header(header),
        Err(()) => response,
    }
}
