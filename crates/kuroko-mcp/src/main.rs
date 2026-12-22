//! `kuroko-mcp`: a game's tools for agents, over MCP's stdio transport.

use std::{io, path::PathBuf, process::ExitCode};

use clap::Parser;
use kuroko_mcp::Server;

#[derive(Parser)]
#[command(
    name = "kuroko-mcp",
    version,
    about = "Lets agents read, check and playtest a game, and look into Kuroko Studio"
)]
struct Cli {
    /// The game's folder
    #[arg(default_value = ".")]
    dir: PathBuf,
}

fn main() -> ExitCode {
    let server = Server::new(Cli::parse().dir, io::stdout());
    match server.run(io::stdin().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
    }
}
