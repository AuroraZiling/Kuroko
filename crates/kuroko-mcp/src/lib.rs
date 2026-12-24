//! The MCP server of a Kuroko game.
//!
//! It speaks JSON-RPC over lines of text, to clients that open with a
//! handshake (up to 2025-11-25) and to those that name the protocol's version
//! in every request (2026-07-28). The [`tools`](Server) read the game from
//! its folder for each call, so that they never answer with an old version.
//! While Kuroko Studio has the game open, there are tools to look into it too.

mod game;
mod language;
mod server;
mod studio;
mod tool;

pub use server::Server;
