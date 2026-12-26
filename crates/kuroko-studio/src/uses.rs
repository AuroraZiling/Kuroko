//! Where the files of the game are used, and another name for one of them.

use std::{collections::BTreeMap, fs};

use kuroko_project::{AssetKind, AssetUse, FileUse, NamedBy, Project};
use kuroko_tools::{files, import};
use serde::Serialize;

use crate::workspace::Workspace;

/// The places that come to one thing of the game.
#[derive(Debug, Serialize)]
pub(crate) struct Uses {
    /// Its files.
    files: Vec<String>,
    places: Vec<Place>,
    /// The game has screens of its own, which may show it without saying so.
    unsure: bool,
}

impl Uses {
    /// The file, the line from 0 and what that says, of every place.
    pub(crate) fn places(&self) -> impl Iterator<Item = (Option<&str>, u32, &str)> {
        let places = self.places.iter();
        places.map(|place| (place.file.as_deref(), place.line, place.words.as_str()))
    }
}

#[derive(Debug, Serialize)]
struct Place {
    /// What the place asks for, which can be another kind: a background is
    /// found for an event picture too.
    kind: AssetKind,
    key: String,
    by: NamedBy,
    /// Nothing where the player looks for it by itself.
    file: Option<String>,
    /// Counted from 0.
    line: u32,
    /// What the line says.
    words: String,
}

/// How often each file of the game leads to `file`.
pub(crate) fn counted(places: &[FileUse]) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for place in places {
        let file = place.at.as_ref().map_or("", |at| at.file.as_str());
        *counts.entry(file).or_default() += 1;
    }
    counts
}

/// The files that the key stands for: those of a prop whose pictures follow
/// one another are its card and all of them.
fn files_of(project: &Project, kind: AssetKind, key: &str) -> Vec<String> {
    let mut files: Vec<String> = project
        .asset(kind, key)
        .map(str::to_owned)
        .into_iter()
        .collect();
    if kind == AssetKind::Prop
        && let Some(frames) = project.prop_frames(key)
    {
        files.push(Project::expected_path(kind, key).replace(".png", ".yaml"));
        files.extend(frames.files);
    }
    files.sort();
    files.dedup();
    files
}

/// Everything that comes to the asset `key`, or asks for it while it has no
/// file. An expression, `character/expression`, is one of `sprite`.
pub(crate) fn of(workspace: &Workspace, kind: AssetKind, key: &str) -> Uses {
    let (project, report) = (workspace.project(), workspace.report());
    let drawn = kind == AssetKind::Sprite;
    let files = match drawn {
        true => Vec::new(),
        false => files_of(project, kind, key),
    };
    let mut found: Vec<FileUse> = Vec::new();
    let mut add = |place: &FileUse| {
        if !found.contains(place) {
            found.push(place.clone());
        }
    };
    if drawn {
        let of = |place: &&FileUse| place.kind == kind && place.key == key;
        report
            .places
            .values()
            .flatten()
            .filter(of)
            .for_each(&mut add);
    } else {
        let of = files.iter().filter_map(|file| report.places.get(file));
        of.flatten().for_each(&mut add);
    }
    let missing = report.unresolved.iter();
    for missing in missing.filter(|missing| missing.kind == kind && missing.key == key) {
        for at in &missing.refs {
            add(&FileUse {
                kind,
                key: key.to_owned(),
                by: NamedBy::Word,
                at: Some(at.clone()),
            });
        }
    }
    let words = |at: &AssetUse| {
        let line = workspace
            .text(&at.file)?
            .lines()
            .nth(at.line as usize - 1)?;
        Some(line.trim().to_owned())
    };
    let places = found
        .into_iter()
        .map(|FileUse { kind, key, by, at }| Place {
            kind,
            key,
            by,
            line: at.as_ref().map_or(0, |at| at.line.saturating_sub(1)),
            words: at.as_ref().and_then(words).unwrap_or_default(),
            file: at.map(|at| at.file),
        });
    Uses {
        files,
        places: places.collect(),
        unsure: project.has_custom_ui(),
    }
}

/// Gives the asset `key` the name `to`, in its place on the disk and in every
/// place that has its name. Where one of them cannot be written it says which,
/// and what was done until then is for the caller to take back.
pub(crate) fn rename(
    workspace: &mut Workspace,
    kind: AssetKind,
    key: &str,
    to: &str,
) -> Result<(), String> {
    let project = workspace.project();
    let old = project.asset(kind, key).map(str::to_owned);
    let old = old.ok_or_else(|| format!("the game has no `{key}`"))?;
    let stem = |file: &str| {
        file.rsplit_once('.')
            .map_or(file.to_owned(), |(stem, _)| stem.to_owned())
    };
    let folder = &old[..old.len() - old.rsplit('/').next().unwrap_or_default().len()];
    let new_stem = format!("{folder}{}", to.rsplit('/').next().unwrap_or(to));
    let cards = |file: &&str| {
        let format = file
            .rsplit_once('.')
            .map_or("", |(_, format)| format)
            .to_lowercase();
        kind.extensions().contains(&format.as_str()) || kind == AssetKind::Prop && format == "yaml"
    };
    // A disk may take two of them for one.
    let like = |file: &str, other: &str| stem(file).to_lowercase() == other.to_lowercase();
    let (mine, all): (Vec<&str>, Vec<&str>) = project
        .asset_files()
        .filter(cards)
        .partition(|file| stem(file) == stem(&old));
    if to.is_empty() || all.iter().any(|file| like(file, &new_stem)) {
        return Err(format!("there is a `{to}` already"));
    }
    let moves: Vec<(String, String)> = mine
        .into_iter()
        .map(|file| {
            let (_, format) = file.rsplit_once('.').unwrap_or_default();
            (file.to_owned(), format!("{new_stem}.{format}"))
        })
        .collect();
    let places: Vec<FileUse> = {
        let all = moves
            .iter()
            .filter_map(|(file, _)| workspace.report().places.get(file));
        let named = all.flatten().filter(|place| place.by == NamedBy::Word);
        named.cloned().collect()
    };

    let mut texts: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut done: Vec<(&str, u32, AssetKind)> = Vec::new();
    for FileUse {
        kind,
        key: written,
        at,
        ..
    } in &places
    {
        let Some(at) = at else { continue };
        if done.contains(&(&at.file, at.line, *kind)) {
            continue;
        }
        done.push((&at.file, at.line, *kind));
        let trouble = || {
            format!(
                "`{written}` cannot be told from the rest in {}:{}",
                at.file, at.line
            )
        };
        let text = workspace.text(&at.file).ok_or_else(trouble)?;
        let lines = texts
            .entry(&at.file)
            .or_insert_with(|| text.split_inclusive('\n').map(str::to_owned).collect());
        let line = lines.get_mut(at.line as usize - 1).ok_or_else(trouble)?;
        let name = match written.starts_with("assets/") {
            // The whole path is written.
            true => moves
                .iter()
                .find(|(file, _)| file == written)
                .map(|(_, to)| to.clone()),
            false => Some(to.to_owned()),
        };
        *line = name
            .and_then(|name| written_anew(line, *kind, written, &name))
            .ok_or_else(trouble)?;
    }
    let texts: Vec<(String, String)> = texts
        .into_iter()
        .map(|(file, lines)| (file.to_owned(), lines.concat()))
        .collect();

    let root = workspace.root().to_owned();
    for (from, to) in &moves {
        let place = |file: &str| {
            files::inside(&root, file).ok_or_else(|| format!("`{file}` is not a file of the game"))
        };
        fs::copy(place(from)?, place(to)?).map_err(|error| format!("`{to}`: {error}"))?;
        import::set_aside(&root, from).map_err(|error| format!("`{from}`: {error:#}"))?;
    }
    for (file, text) in &texts {
        workspace
            .put(file, text)
            .map_err(|error| error.to_string())?;
    }
    workspace.sync().map_err(|error| error.to_string())?;

    // Every place that came to it by name still does, whatever the names are elsewhere.
    let report = workspace.report();
    let now: Vec<&FileUse> = moves
        .iter()
        .filter_map(|(_, file)| report.places.get(file))
        .flatten()
        .collect();
    for place in &places {
        let there = |now: &&&FileUse| {
            let line = |place: &FileUse| place.at.as_ref().map(|at| (at.file.clone(), at.line));
            now.kind == place.kind && now.by == NamedBy::Word && line(now) == line(place)
        };
        if let (None, Some(at)) = (now.iter().find(there), &place.at) {
            return Err(format!(
                "{}:{} would not find it by the new name",
                at.file, at.line
            ));
        }
    }
    Ok(())
}

/// A line with `to` where it names `key` as something of `kind`; `None` where
/// that cannot be told from the other words of the line.
fn written_anew(line: &str, kind: AssetKind, key: &str, to: &str) -> Option<String> {
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-');
    let mut quoted = false;
    let mut found: Vec<(usize, bool)> = Vec::new();
    for (at, c) in line.char_indices() {
        if c == '"' {
            quoted = !quoted;
        }
        let rest = &line[at..];
        let starts = rest.starts_with(key) && !line[..at].ends_with(is_part);
        if starts && !rest[key.len()..].starts_with(is_part) {
            found.push((at, quoted));
        }
    }
    // As the subject of a directive or the voice of a line it can be nothing else.
    let directive = match kind {
        AssetKind::Effect | AssetKind::Particle => "@fx",
        AssetKind::Transition | AssetKind::Mask => "",
        kind => &format!("@{}", kind.as_str()),
    };
    let subject = |&&(at, _): &&(usize, bool)| {
        let before = &line[..at];
        let word = before.trim_end();
        match kind {
            // As in `rule("masks/clock.png", 1s)`.
            AssetKind::Mask => {
                let before = before.strip_suffix("masks/").unwrap_or(before);
                before.trim_end_matches('"').ends_with('(')
            }
            AssetKind::Voice if before.ends_with("voice=") => true,
            _ => !directive.is_empty() && word.len() < before.len() && word.ends_with(directive),
        }
    };
    let subjects: Vec<usize> = found.iter().filter(subject).map(|(at, _)| *at).collect();
    let script = line.trim_start().starts_with('@') || line.trim_start().starts_with("**");
    let call = line.trim_start().starts_with("@call ");
    let places = match subjects.is_empty() {
        false => subjects,
        true => {
            // The words of a script are in quotes, but for masks. A data file has
            // the name by itself.
            let alone =
                |at: usize| line[..at].ends_with('"') && line[at + key.len()..].starts_with('"');
            // As the first word of `image: image`.
            let is_key =
                |at: usize| line[..at].trim().is_empty() && line[at + key.len()..].starts_with(':');
            let may = |&&(at, quoted): &&(usize, bool)| match script {
                // What a call is given is in quotes, and nothing else is there.
                true if call => alone(at),
                true => quoted == (kind == AssetKind::Mask),
                false if is_key(at) => false,
                false => alone(at) || !quoted,
            };
            let left: Vec<usize> = found.iter().filter(may).map(|(at, _)| *at).collect();
            (left.len() == 1).then_some(left)?
        }
    };
    let mut new = String::new();
    let mut from = 0;
    for at in places {
        new += &line[from..at];
        new += to;
        from = at + key.len();
    }
    Some(new + &line[from..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::Folder;

    const MANIFEST: &str = r#"{
  "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a",
  "music": {
    "hill": { "title": "On the hill" }
  },
  "gallery": { "groups": [{ "title": "All", "cgs": ["hill"] }] }
}"#;

    fn game(name: &str) -> (Folder, Workspace) {
        let folder = Folder::new(name);
        folder.write("kuroko.json", MANIFEST);
        folder.write(
            "scenes/a.scene.md",
            "## start\n@bg hill \"a hill, and another hill\" transition=rule(\"masks/hill.png\", 1s)\n@bgm hill loop_start=1.5 loop_end=9\n**Mio** (voice=hill): Up the hill.\n@cg hill\n@bg hill_far\n@ending done\n",
        );
        folder.write(
            "scenes/b.scene.md",
            "## start\n@bg   hill   transition=fade(1s)\n@bg hill\n@ending over\n",
        );
        folder.write("characters/mio.yaml", "id: mio\nname: Mio\n");
        for file in [
            "bg/hill.png",
            "bg/hill_far.png",
            "masks/hill.png",
            "audio/bgm/hill.ogg",
            "audio/voice/hill.ogg",
        ] {
            folder.write(&format!("assets/{file}"), file);
        }
        let workspace = Workspace::open(&folder.0).expect("a game");
        (folder, workspace)
    }

    fn found(workspace: &Workspace, kind: AssetKind, key: &str) -> Vec<(AssetKind, String, u32)> {
        let places = of(workspace, kind, key).places.into_iter();
        places
            .map(|place| (place.kind, place.file.unwrap_or_default(), place.line))
            .collect()
    }

    #[test]
    fn a_file_has_the_places_that_come_to_it() {
        let (_folder, workspace) = game("uses");
        let (a, b) = (
            "scenes/a.scene.md".to_owned(),
            "scenes/b.scene.md".to_owned(),
        );
        use AssetKind::*;
        // The event picture is a background, and the gallery shows it as well.
        assert_eq!(
            found(&workspace, Bg, "hill"),
            [
                (Bg, a.clone(), 1),
                (Cg, a.clone(), 4),
                (Bg, b.clone(), 1),
                (Bg, b, 2),
                (Cg, "kuroko.json".to_owned(), 5),
            ]
        );
        assert_eq!(found(&workspace, Mask, "hill"), [(Mask, a.clone(), 1)]);
        assert_eq!(found(&workspace, Voice, "hill"), [(Voice, a, 3)]);
    }

    #[test]
    fn another_name_is_written_wherever_it_was_and_nowhere_else() {
        let (folder, mut workspace) = game("rename");
        rename(&mut workspace, AssetKind::Bg, "hill", "slope").expect("renamed");
        let text = folder.read("scenes/a.scene.md");
        assert!(text.contains("@bg slope \"a hill, and another hill\" transition=rule(\"masks/hill.png\", 1s)\n@bgm hill"), "{text}");
        assert!(
            text.contains("(voice=hill): Up the hill.\n@cg slope\n@bg hill_far\n"),
            "{text}"
        );
        assert!(
            folder
                .read("scenes/b.scene.md")
                .contains("@bg   slope   transition=fade(1s)\n@bg slope\n")
        );
        assert!(folder.read("kuroko.json").contains(r#""cgs": ["slope"]"#));
        assert!(folder.read("kuroko.json").contains(r#""hill": { "title""#));
        assert_eq!(folder.read("assets/bg/slope.png"), "bg/hill.png");
        assert!(!folder.0.join("assets/bg/hill.png").exists());

        rename(&mut workspace, AssetKind::Bgm, "hill", "climb").expect("renamed");
        assert!(
            folder
                .read("scenes/a.scene.md")
                .contains("@bgm climb loop_start=1.5 loop_end=9")
        );
        assert!(
            folder
                .read("kuroko.json")
                .contains(r#""climb": { "title": "On the hill" }"#)
        );
        rename(&mut workspace, AssetKind::Mask, "hill", "wipe").expect("renamed");
        assert!(
            folder
                .read("scenes/a.scene.md")
                .contains("rule(\"masks/wipe.png\", 1s)")
        );
        rename(&mut workspace, AssetKind::Voice, "hill", "mio_1").expect("renamed");
        assert!(
            folder
                .read("scenes/a.scene.md")
                .contains("(voice=mio_1): Up the hill.")
        );
    }

    #[test]
    fn what_a_call_is_given_is_renamed_in_its_quotes() {
        let (folder, mut workspace) = game("called");
        folder.write(
            "ui/extensions.json",
            r#"{ "calls": { "ui:Map": { "kind": "ui", "module": "./Map.tsx", "args_schema": {
                "over": { "type": "asset", "kind": "bg" }, "title": { "type": "string" } } } } }"#,
        );
        folder.write("ui/Map.tsx", "");
        let text = folder.read("scenes/b.scene.md").replace(
            "@ending",
            "@call ui:Map(title=\"a hill\", over=\"hill\")\n@ending",
        );
        folder.write("scenes/b.scene.md", &text);
        workspace.sync().expect("a game");
        assert!(found(&workspace, AssetKind::Bg, "hill").contains(&(
            AssetKind::Bg,
            "scenes/b.scene.md".to_owned(),
            3
        )));
        rename(&mut workspace, AssetKind::Bg, "hill", "slope").expect("renamed");
        let text = folder.read("scenes/b.scene.md");
        assert!(
            text.contains("@call ui:Map(title=\"a hill\", over=\"slope\")"),
            "{text}"
        );
    }

    #[test]
    fn a_name_that_is_taken_is_refused() {
        let (folder, mut workspace) = game("taken");
        for name in ["hill_far", "Hill_Far", ""] {
            assert!(rename(&mut workspace, AssetKind::Bg, "hill", name).is_err());
        }
        assert_eq!(folder.read("assets/bg/hill.png"), "bg/hill.png");
    }
}
