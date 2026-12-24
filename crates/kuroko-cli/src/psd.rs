//! `kuroko psd`: a character out of a file with layers.

use std::path::Path;

use kuroko_tools::{
    Game,
    layers::{self, Drawn},
};

use crate::output::{Outcome, Output};

pub(crate) fn run(
    output: &Output,
    dir: &Path,
    character: Option<&str>,
    from: &Path,
) -> anyhow::Result<Outcome> {
    let game = Game::open(dir)?;
    let drawn = layers::import_psd(dir, game.project(), character, from)?;
    output.result(&drawn, lines)?;
    Ok(Outcome::Clean)
}

fn lines(drawn: &Drawn) -> String {
    let mut text = String::new();
    for file in &drawn.files {
        text.push_str(&format!("{file}\n"));
    }
    for problem in &drawn.left_out {
        text.push_str(&format!("left out: {problem}\n"));
    }
    for name in &drawn.gone {
        text.push_str(&format!(
            "`{name}` is no longer in the file; the card keeps it\n"
        ));
    }
    let mut has = vec![format!("{} expressions", drawn.expressions.len())];
    for (names, what) in [(&drawn.outfits, "outfits"), (&drawn.poses, "poses")] {
        if !names.is_empty() {
            has.push(format!("{} {what}", names.len()));
        }
    }
    let how = if drawn.new { " is new:" } else { ":" };
    text.push_str(&format!("`{}`{how} {}", drawn.character, has.join(", ")));
    text
}
