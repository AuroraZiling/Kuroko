//! Tables. A spreadsheet may move, add and leave out columns: they are found
//! by their names.

use anyhow::{Context as _, bail};
use kuroko_project::TextRow;

use super::{EXCHANGE_VERSION, Entry, place, state};

/// What a cell of a spreadsheet starts with when it is a formula.
const FORMULA: [char; 6] = ['=', '+', '-', '@', '\t', '\''];

/// One line of a table.
pub(crate) fn line(cells: &[&str]) -> String {
    let cells: Vec<_> = cells
        .iter()
        .map(|cell| {
            // Else it would be calculated, and what it says lost.
            let guard = if cell.starts_with(FORMULA) { "'" } else { "" };
            match cell.contains([',', '"', '\n', '\r', '\t', ';']) || !guard.is_empty() {
                true => format!("\"{guard}{}\"", cell.replace('"', "\"\"")),
                false => (*cell).to_owned(),
            }
        })
        .collect();
    cells.join(",") + "\r\n"
}

pub(super) fn write(rows: &[TextRow]) -> String {
    let first = format!("kuroko {EXCHANGE_VERSION}");
    // Excel takes a file without the mark for one in the system's old encoding.
    let mut file = "\u{feff}".to_owned();
    file += &line(&[&first, "where", "speaker", "source", "translation", "state"]);
    for row in rows {
        let speaker = row.speaker.as_deref().unwrap_or_default();
        file += &line(&[
            &row.key,
            &place(row),
            speaker,
            &row.source,
            &row.text,
            state(row),
        ]);
    }
    file
}

pub(super) fn entries(text: &str) -> anyhow::Result<Vec<Entry>> {
    let mut rows = read(text).into_iter();
    let head = rows.next().unwrap_or_default();
    let column = |name: &str| {
        head.iter()
            .position(|cell| cell.trim().eq_ignore_ascii_case(name))
    };
    let version = head.iter().enumerate().find_map(|(at, cell)| {
        let version = cell.trim().to_ascii_lowercase();
        Some((at, version.strip_prefix("kuroko ")?.trim().to_owned()))
    });
    let Some((key, version)) = version else {
        bail!("it has no column `kuroko {EXCHANGE_VERSION}` with the keys of the texts");
    };
    let version: u32 = version.parse().unwrap_or(u32::MAX);
    if version > EXCHANGE_VERSION {
        bail!("it is of a newer version of Kuroko");
    }
    let made = column("translation").context("it has no column `translation`")?;
    let (source, state) = (column("source"), column("state"));
    let entries = rows.filter_map(|cells| {
        let cell = |at: usize| cells.get(at).map(|cell| unguarded(cell).to_owned());
        let key = cell(key).filter(|key| !key.trim().is_empty())?;
        Some(Entry {
            key: key.trim().to_owned(),
            source: source.and_then(cell).filter(|source| !source.is_empty()),
            text: cell(made).unwrap_or_default(),
            done: state
                .and_then(cell)
                .is_some_and(|state| state.trim().eq_ignore_ascii_case("done")),
        })
    });
    Ok(entries.collect())
}

fn unguarded(cell: &str) -> &str {
    match cell.strip_prefix('\'') {
        Some(rest) if rest.starts_with(FORMULA) => rest,
        _ => cell,
    }
}

/// The cells of a table, between commas or what else its first line has.
pub(crate) fn read(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let head = text.lines().next().unwrap_or_default();
    let often = |mark: char| head.matches(mark).count();
    let separator = [',', '\t', ';']
        .into_iter()
        .rev()
        .max_by_key(|mark| often(*mark))
        .unwrap_or(',');
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let mut letters = text.chars().peekable();
    let mut quoted = false;
    while let Some(c) = letters.next() {
        match c {
            '"' if quoted => {
                if letters.next_if_eq(&'"').is_some() {
                    cell.push('"');
                } else {
                    quoted = false;
                }
            }
            c if quoted => cell.push(c),
            '"' if cell.is_empty() => quoted = true,
            c if c == separator => row.push(std::mem::take(&mut cell)),
            '\r' if letters.peek() == Some(&'\n') => {}
            '\n' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|row| row.iter().any(|cell| !cell.is_empty()));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_of_every_kind_are_read() {
        let cells = |text: &str| read(text);
        assert_eq!(
            cells("a,b\n1,\"2\n\"\"3\"\"\"\n"),
            [["a", "b"], ["1", "2\n\"3\""]]
        );
        assert_eq!(cells("a;b\r\n\"1,5\";2"), [["a", "b"], ["1,5", "2"]]);
        assert_eq!(cells("a\tb\n1\t2\n\n"), [["a", "b"], ["1", "2"]]);
        assert_eq!(cells(&line(&["=1", "a\"b", "c"])), [["'=1", "a\"b", "c"]]);
        assert_eq!(unguarded("'=1"), "=1");
        assert_eq!(unguarded("'tis"), "'tis");
    }
}
