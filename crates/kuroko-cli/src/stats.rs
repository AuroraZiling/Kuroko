//! `kuroko stats`.

use std::path::Path;

use kuroko_project::{Amount, CountUnit, Stats};
use kuroko_tools::Game;

use crate::output::{Outcome, Output};

pub(crate) fn run(output: &Output, dir: &Path) -> anyhow::Result<Outcome> {
    let game = Game::open(dir)?;
    output.result(&game.project().stats(), lines)?;
    Ok(Outcome::Clean)
}

fn amount(unit: CountUnit, amount: &Amount) -> String {
    let unit = match unit {
        CountUnit::Words => "words",
        CountUnit::Characters => "characters",
    };
    format!("{:>7} {unit} in {} lines", amount.count, amount.lines)
}

fn lines(stats: &Stats) -> String {
    let mut text = format!(
        "{}: {}, about {}\n{} menus with {} options, {} endings, {} of {} voices recorded\n",
        stats.language,
        amount(stats.unit, &stats.total).trim_start(),
        time(stats.total.minutes),
        stats.choices,
        stats.total.options,
        stats.endings,
        stats.voiced,
        stats.to_voice,
    );
    text.push_str("\nScenes\n");
    for scene in &stats.scenes {
        text.push_str(&format!(
            "{}  {}\n",
            amount(stats.unit, &scene.amount),
            scene.scene
        ));
    }
    text.push_str("\nSpeakers\n");
    for speaker in &stats.speakers {
        let name = speaker.name.as_deref().unwrap_or("(narrator)");
        text.push_str(&format!(
            "{}  {name}\n",
            amount(stats.unit, &speaker.amount)
        ));
    }
    let others = &stats.languages[1..];
    if !others.is_empty() {
        text.push_str("\nTranslations\n");
    }
    for language in others {
        let progress = language.translation.unwrap_or_default();
        text.push_str(&format!(
            "{}  {}: {} of {} texts, {} from older words, {} voices\n",
            amount(language.unit, &language.amount),
            language.language,
            progress.texts - progress.missing,
            progress.texts,
            progress.outdated,
            language.voiced,
        ));
    }
    text
}

fn time(minutes: f64) -> String {
    let minutes = minutes.ceil() as u64;
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}
