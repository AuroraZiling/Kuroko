//! `kuroko model`: what is in the model of a character.

use std::path::Path;

use kuroko_tools::models::{self, Described};

use crate::output::{Outcome, Output};

pub(crate) fn run(
    output: &Output,
    dir: &Path,
    character: &str,
    from: Option<&Path>,
) -> anyhow::Result<Outcome> {
    let model = models::describe(dir, character, from)?;
    output.result(&model, lines)?;
    Ok(Outcome::of(model.problem.is_none()))
}

fn lines(model: &Described) -> String {
    let kind = model.kind.unwrap_or("no model");
    let mut text = format!("{} ({kind})\n", model.file);
    if !model.everywhere {
        text.push_str(
            "Only players built for such models show it; the others show the pictures of the \
             card.\n",
        );
    }
    if let Some(problem) = &model.problem {
        text.push_str(&format!("It cannot be shown: {problem}\n"));
    }
    let Some(has) = &model.has else { return text };
    let mut list = |what: &str, all: Vec<String>| {
        if !all.is_empty() {
            text.push_str(&format!("{what}:\n"));
            all.iter()
                .for_each(|one| text.push_str(&format!("  {one}\n")));
        }
    };
    let motions = has.motions.iter();
    let motions = motions.map(|motion| format!("{} ({:.1} s)", motion.name, motion.seconds));
    list("Motions", motions.collect());
    list("Expressions", has.expressions.clone());
    list("Skins", has.skins.clone());
    let parameters = has.parameters.iter();
    let parameters = parameters.map(|one| {
        let (least, most) = (one.least, one.most);
        format!("{} ({least} to {most}, usually {})", one.name, one.usual)
    });
    list("Parameters", parameters.collect());
    list("Opens the mouth", has.mouth.clone());
    list("Closes the eyes", has.blink.clone());
    text
}
