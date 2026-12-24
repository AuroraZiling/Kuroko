//! What `nsh` runs as `wasm-bindgen` on a player for the web.
//!
//! The stage on the graphics card calls the browser through `wasm-bindgen`,
//! and the program of that name writes the JavaScript for it. It has to be of
//! the very version of the crate, which everybody who builds Kuroko would have
//! to install by hand. This is the same code as a part of the workspace, so
//! that `Cargo.lock` keeps both at one version. `nsh` finds it by
//! `NSH_WASM_BINDGEN`; only the options that `nsh` gives are here.

use std::path::PathBuf;

use anyhow::ensure;
use clap::Parser;
use wasm_bindgen_cli_support::Bindgen;

/// Writes the JavaScript that a WebAssembly module calls the browser with
#[derive(Parser)]
#[command(name = "wasm-bindgen", version = &*wasm_bindgen_shared::version().leak())]
struct Cli {
    /// The module that Cargo built
    module: PathBuf,
    /// The kind of page it is for: always `web`
    #[arg(long)]
    target: String,
    /// The folder for what it writes
    #[arg(long)]
    out_dir: PathBuf,
    /// The name of the files in it
    #[arg(long)]
    out_name: String,
    /// Writes no types for TypeScript
    #[arg(long)]
    no_typescript: bool,
    /// Leaves out where the module is, as the page hands it over
    #[arg(long)]
    omit_default_module_path: bool,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    ensure!(cli.target == "web", "only `--target web` is here");
    Bindgen::new()
        .input_path(cli.module)
        .web(true)?
        .typescript(!cli.no_typescript)
        .omit_default_module_path(cli.omit_default_module_path)
        .out_name(&cli.out_name)
        .generate(cli.out_dir)
}
