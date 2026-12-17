//! Check a local data-only manifest through stdin without building the author's code.
#![forbid(unsafe_code)]
use kosh_plugin_sdk::{MAX_MANIFEST_BYTES, SnippetPack};
use std::io::{self, Read};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut source = String::new();
    io::stdin()
        .lock()
        .take(MAX_MANIFEST_BYTES as u64 + 1)
        .read_to_string(&mut source)?;
    let pack = SnippetPack::parse(&source)?;
    println!("{} {} OK", pack.id(), pack.version());
    Ok(())
}
