//! `kuroko init`.

use std::path::Path;

use kuroko_tools::init;

use crate::output::{Outcome, Output};

pub(crate) fn run(
    output: &Output,
    dir: &Path,
    title: Option<String>,
    id: Option<String>,
) -> anyhow::Result<Outcome> {
    let created = init::run(dir, title, id)?;
    output.result(&created, |created| {
        format!(
            "Created {} in {}\n\n  kuroko check {dir}\n  kuroko playtest {dir}\n  kuroko export {dir} --target web --out dist",
            created.title,
            created.dir,
            dir = created.dir,
        )
    })?;
    Ok(Outcome::Clean)
}
