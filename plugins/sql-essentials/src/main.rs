#![forbid(unsafe_code)]

use kosh_plugin_sdk::{SnippetPack, serve};
use std::{
    env,
    io::{self, Write},
};

const SOURCE: &str = include_str!("../extension.toml");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let action = args.next().unwrap_or_else(|| "--help".into());
    if args.next().is_some() {
        return Err("Expected a single command".into());
    }
    let pack = SnippetPack::parse(SOURCE)?;
    if pack.id() != "sql-essentials" || pack.version() != env!("CARGO_PKG_VERSION") {
        return Err("Embedded manifest and binary version disagree".into());
    }
    match action.to_str() {
        Some("--stdio") => serve(&pack, io::stdin().lock(), io::stdout().lock())?,
        Some("--manifest") => io::stdout().lock().write_all(SOURCE.as_bytes())?,
        Some("--check") => println!("{} {} OK", pack.id(), pack.version()),
        Some("--help" | "-h") => println!("kosh-sql-essentials --stdio | --manifest | --check"),
        _ => return Err("Unknown command. Use --help for usage.".into()),
    }
    Ok(())
}
