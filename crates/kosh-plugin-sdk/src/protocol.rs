use crate::{MAX_RESULTS, Snippet, SnippetPack, valid_prefix};
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, Cursor, Read, Write};

pub const PROTOCOL_VERSION: u32 = 1;
/// Both frame limits include the terminating newline.
pub const MAX_REQUEST_BYTES: usize = 4096;
pub const MAX_RESPONSE_BYTES: usize = 64 * 1024;

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "method", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Describe {
        id: u32,
    },
    Complete {
        id: u32,
        prefix: String,
        #[serde(default)]
        limit: Option<usize>,
    },
}

#[derive(Serialize)]
#[serde(untagged)]
enum Reply<'a> {
    Description {
        id: u32,
        result: Description<'a>,
    },
    Completions {
        id: u32,
        result: Vec<&'a Snippet>,
    },
    Error {
        id: Option<u32>,
        error: &'static str,
    },
}

#[derive(Serialize)]
struct Description<'a> {
    api: u32,
    id: &'a str,
    name: &'a str,
    version: &'a str,
    description: &'a str,
    enabled: bool,
    capabilities: [&'static str; 1],
}

fn handle<'a>(pack: &'a SnippetPack, input: &[u8]) -> Reply<'a> {
    match serde_json::from_slice(input) {
        Ok(Request::Describe { id }) => Reply::Description {
            id,
            result: Description {
                api: PROTOCOL_VERSION,
                id: pack.id(),
                name: &pack.0.name,
                version: pack.version(),
                description: &pack.0.description,
                enabled: pack.0.enabled,
                capabilities: ["complete"],
            },
        },
        Ok(Request::Complete { id, prefix, limit }) => {
            let limit = limit.unwrap_or(MAX_RESULTS);
            if !valid_prefix(&prefix) || !(1..=MAX_RESULTS).contains(&limit) {
                Reply::Error {
                    id: Some(id),
                    error: "invalid_parameters",
                }
            } else {
                Reply::Completions {
                    id,
                    result: pack.complete(&prefix, limit),
                }
            }
        }
        Err(_) => Reply::Error {
            id: None,
            error: "invalid_request",
        },
    }
}

/// Process one JSON line at a time. An oversized or unterminated request ends
/// the stream so its suffix can never become a second command.
pub fn serve(
    pack: &SnippetPack,
    mut input: impl BufRead,
    mut output: impl Write,
) -> io::Result<()> {
    let mut request = Vec::with_capacity(MAX_REQUEST_BYTES);
    let mut buffer = vec![0; MAX_RESPONSE_BYTES];
    loop {
        request.clear();
        if input
            .by_ref()
            .take(MAX_REQUEST_BYTES as u64)
            .read_until(b'\n', &mut request)?
            == 0
        {
            return Ok(());
        }
        let framed = request.last() == Some(&b'\n');
        let reply = if framed {
            handle(pack, &request)
        } else {
            Reply::Error {
                id: None,
                error: "invalid_frame",
            }
        };
        // Serialize into a fixed buffer before writing any part of a response.
        let mut frame = Cursor::new(&mut buffer[..]);
        serde_json::to_writer(&mut frame, &reply)?;
        frame.write_all(b"\n")?;
        let end = frame.position() as usize;
        output.write_all(&buffer[..end])?;
        output.flush()?;
        if !framed {
            return Ok(());
        }
    }
}
