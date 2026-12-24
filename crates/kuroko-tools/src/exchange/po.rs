//! PO files, as translators' programs read them.

use anyhow::bail;
use kuroko_project::{Project, TextRow, TextState};

use super::{EXCHANGE_VERSION, Entry, place};

const VERSION: &str = "X-Kuroko-Version";

fn quoted(name: &str, text: &str) -> String {
    let escaped = |text: &str| {
        text.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\t', "\\t")
            .replace('\r', "\\r")
            .replace('\n', "\\n")
    };
    if !text.contains('\n') {
        return format!("{name} \"{}\"\n", escaped(text));
    }
    let lines = text.split_inclusive('\n');
    let lines = lines.map(|line| format!("\"{}\"\n", escaped(line)));
    format!("{name} \"\"\n{}", lines.collect::<String>())
}

pub(super) fn write(rows: &[TextRow], project: &Project, language: &str) -> String {
    let manifest = &project.manifest;
    let title = manifest.title.replace(['\n', '\r'], " ");
    let header = format!(
        "Project-Id-Version: {title} {}\nLanguage: {}\nMIME-Version: 1.0\n\
         Content-Type: text/plain; charset=UTF-8\nContent-Transfer-Encoding: 8bit\n\
         {VERSION}: {EXCHANGE_VERSION}\n",
        manifest.version,
        language.replace('-', "_"),
    );
    let mut file = format!("{}{}", quoted("msgid", ""), quoted("msgstr", &header));
    for row in rows {
        file.push('\n');
        if let Some(speaker) = &row.speaker {
            file += &format!("#. {}\n", speaker.replace('\n', " "));
        }
        let place = place(row);
        if row.file.is_some() {
            file += &format!("#: {place}\n");
        } else if !place.is_empty() {
            file += &format!("#. {place}\n");
        }
        if row.state == TextState::Outdated {
            file += "#, fuzzy\n";
        }
        if let Some(was) = &row.was {
            for line in quoted("msgid", was).lines() {
                file += &format!("#| {line}\n");
            }
        }
        file += &quoted("msgctxt", &row.key);
        file += &quoted("msgid", &row.source);
        file += &quoted("msgstr", &row.text);
    }
    file
}

#[derive(Default)]
struct Reading {
    context: Option<String>,
    source: Option<String>,
    text: Option<String>,
    fuzzy: bool,
}

pub(super) fn entries(text: &str) -> anyhow::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut now = Reading::default();
    let mut end = |now: &mut Reading| -> anyhow::Result<()> {
        let Reading {
            context,
            source,
            text,
            fuzzy,
        } = std::mem::take(now);
        let text = text.unwrap_or_default();
        match (context, source) {
            (Some(key), source) => entries.push(Entry {
                key,
                source: source.filter(|source| !source.is_empty()),
                text,
                done: !fuzzy,
            }),
            // The header.
            (None, Some(source)) if source.is_empty() => {
                let version = text.lines().find_map(|line| line.strip_prefix(VERSION));
                let version =
                    version.and_then(|rest| rest.trim_start_matches(':').trim().parse().ok());
                if version.is_some_and(|version: u32| version > EXCHANGE_VERSION) {
                    bail!("it is of a newer version of Kuroko");
                }
            }
            _ => {}
        }
        Ok(())
    };
    // Which of the three texts the lines go on with.
    let mut part = 0;
    for (at, line) in text.lines().enumerate() {
        let line = line.trim();
        if let Some(comment) = line.strip_prefix('#') {
            // A comment stands before its entry. What is left out is one too.
            if now.text.is_some() {
                end(&mut now)?;
            }
            now.fuzzy |= comment.starts_with(',') && comment.contains("fuzzy");
            continue;
        }
        let words = [("msgctxt", 1), ("msgid", 2), ("msgstr", 3)];
        let word = words.iter().find_map(|(word, part)| {
            let rest = line.strip_prefix(word)?;
            Some((*part, rest.trim_start()))
        });
        let rest = match word {
            Some((next, rest)) => {
                if next < 3 && now.text.is_some() {
                    end(&mut now)?;
                }
                part = next;
                rest
            }
            None if line.is_empty() => continue,
            None => line,
        };
        let said = rest
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'));
        let Some(said) = said else {
            bail!("line {} is no line of a PO file: `{line}`", at + 1);
        };
        let to = match part {
            1 => &mut now.context,
            2 => &mut now.source,
            3 => &mut now.text,
            _ => bail!("line {} belongs to no entry", at + 1),
        };
        to.get_or_insert_default().push_str(&plain(said));
    }
    end(&mut now)?;
    Ok(entries)
}

fn plain(escaped: &str) -> String {
    let mut text = String::with_capacity(escaped.len());
    let mut letters = escaped.chars();
    while let Some(c) = letters.next() {
        text.push(match c {
            '\\' => match letters.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                Some(other) => other,
                None => '\\',
            },
            c => c,
        });
    }
    text
}
