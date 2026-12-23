//! Puts the templates of new games into the program, for `kuroko init`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let templates = manifest.join("../../templates");
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets it"));
    for (folder, module) in [("starter-game", "starter.rs"), ("empty-game", "empty.rs")] {
        let template = templates.join(folder);
        println!("cargo::rerun-if-changed={}", template.display());
        fs::write(out.join(module), listed(&template)).expect("the build directory can be written");
    }
}

/// The files of a template with their content, as a Rust expression.
fn listed(template: &Path) -> String {
    let mut files = Vec::new();
    collect(template, String::new(), &mut files);
    files.sort();
    let mut code = String::from("&[\n");
    for (name, path) in files {
        writeln!(code, "    ({name:?}, include_bytes!({path:?})),").expect("a string takes it");
    }
    code.push_str("]\n");
    code
}

/// Every file of the template but what `kuroko` builds in it.
fn collect(folder: &Path, prefix: String, files: &mut Vec<(String, PathBuf)>) {
    for entry in fs::read_dir(folder).expect("the template can be read") {
        let entry = entry.expect("the template can be read");
        let name = entry
            .file_name()
            .into_string()
            .expect("template names are UTF-8");
        if name == ".kuroko" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            collect(&path, format!("{prefix}{name}/"), files);
        } else {
            let path = path.canonicalize().expect("the file exists");
            files.push((format!("{prefix}{name}"), path));
        }
    }
}
