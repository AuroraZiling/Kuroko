//! What can be written at the caret of a scene.

use std::collections::BTreeSet;

use kuroko_project::{
    ArgSpec, AssetKind, CheckReport, Control, Dress, FieldHint, FieldType, Project, Scene,
};
use kuroko_script::{Shorthand, Shorthands, Value, ast::Slot};
use serde::Serialize;

use crate::{
    card::{self, Field, FieldKind, literal},
    text::Position,
};

/// One thing to write, as NSH's `Editor` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// What the list shows.
    pub label: String,
    /// More about it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// What is written, when it is not the label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub insert_text: Option<String>,
}

impl Item {
    fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            detail: None,
            insert_text: None,
        }
    }

    fn detail(mut self, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        self.detail = (!detail.is_empty()).then_some(detail);
        self
    }

    fn insert(mut self, text: impl Into<String>) -> Self {
        self.insert_text = Some(text.into());
        self
    }
}

/// The characters after which the editor asks at once.
pub const TRIGGERS: &str = "@/#=*({.: ";

/// Every directive with an example its form is read from, and what it does.
pub const DIRECTIVES: &[(&str, &str, &str)] = &[
    ("bg", "@bg x", "Change the background"),
    ("cg", "@cg x", "Show an event picture"),
    (
        "show",
        "@show x",
        "Show a character or change their expression",
    ),
    ("move", "@move x", "Move a character"),
    ("hide", "@hide x", "Hide a character"),
    ("prop", "@prop x", "Put a thing on stage, or clear it"),
    (
        "camera",
        "@camera reset",
        "Zoom, pan, lean or shake the view",
    ),
    ("fx", "@fx glitch", "Add or clear an effect"),
    ("animate", "@animate rin nod", "Play an animation"),
    ("video", "@video x", "Play a video"),
    ("bgm", "@bgm x", "Play music"),
    ("bgs", "@bgs x y", "Play an ambient loop"),
    ("se", "@se x", "Play a sound"),
    ("voice", "@voice x", "Play a voice line"),
    ("stop", "@stop all", "Stop music, ambience or a voice"),
    (
        "mode",
        "@mode adv",
        "Switch between the text box and full pages",
    ),
    ("hud", "@hud show", "Show or hide the HUD"),
    ("wait", "@wait 1s", "Pause for a moment"),
    ("set", "@set x = 1", "Change a variable"),
    (
        "random",
        "@random x = 1..6",
        "Roll a number into a variable",
    ),
    (
        "local",
        "@local x = 1",
        "Keep a value until the called label returns",
    ),
    ("choice", "", "Let the player choose"),
    ("if", "@if x", "Continue only when something holds"),
    ("elif", "@elif x", "Otherwise, when something else holds"),
    ("else", "@else", "Otherwise"),
    ("endif", "@endif", "End the condition"),
    ("jump", "@jump #x", "Continue at a label"),
    (
        "call",
        "@call ui:X()",
        "Play a label and come back, or open one of the game's own screens",
    ),
    ("ending", "@ending x", "End the story"),
    (
        "return",
        "@return",
        "Go back to the call, or to the title screen",
    ),
];

/// A directive of the project's own with everything it has to be given.
pub fn example(name: &str, own: &Shorthand) -> String {
    let needed = own.params.iter().filter(|(_, usual)| usual.is_none());
    let needed = needed.map(|(param, _)| format!(" {param}=x"));
    format!("@{name}{}", needed.collect::<String>())
}

/// What fits at `at` in `text`, the text of `file`. The editor narrows the
/// list down by the word before the caret.
pub fn complete(
    project: &Project,
    report: &CheckReport,
    file: &str,
    text: &str,
    at: Position,
) -> Vec<Item> {
    let offset = at.offset(text);
    let start = text[..offset].rfind('\n').map_or(0, |newline| newline + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |end| offset + end);
    let finder = Finder {
        project,
        report,
        scene: project.scene_in(file),
        after: &text[offset..end],
    };
    finder.line(text[start..offset].trim_start())
}

struct Finder<'a> {
    project: &'a Project,
    report: &'a CheckReport,
    scene: Option<&'a Scene>,
    /// The rest of the line.
    after: &'a str,
}

/// Whether a string is open at the end of `text`.
fn in_string(text: &str) -> bool {
    let mut escaped = false;
    text.chars().fold(false, |open, c| {
        let flips = c == '"' && !escaped;
        escaped = c == '\\' && !escaped;
        open != flips
    })
}

impl Finder<'_> {
    fn line(&self, before: &str) -> Vec<Item> {
        if before.starts_with('@') {
            return self.directive(before, false);
        }
        if let Some(option) = before.strip_prefix("- ") {
            return self.option(option);
        }
        if let Some(name) = before.strip_prefix("**") {
            return match name.split_once("**") {
                None => self.speakers(),
                Some((speaker, rest)) => self.speech(speaker, rest),
            };
        }
        self.inline(before)
    }

    fn option(&self, before: &str) -> Vec<Item> {
        if let Some((_, actions)) = before.split_once("->") {
            let action = actions
                .rmatch_indices(';')
                .find(|(at, _)| !in_string(&actions[..*at]))
                .map_or(actions, |(at, _)| &actions[at + 1..]);
            let action = action.trim_start();
            return match action.is_empty() {
                true => self.directives("@", true),
                false => self.directive(action, true),
            };
        }
        if let Some((_, guard)) = before.rsplit_once('[')
            && !guard.contains(']')
        {
            let part = guard.rsplit(',').next().unwrap_or(guard);
            return match part.split_once(':') {
                Some((name, _)) if name.trim() == "hint" => Vec::new(),
                Some((_, condition)) if !in_string(condition) => self.expression(),
                Some(_) => Vec::new(),
                None => vec![
                    Item::new("if").detail("offered only when").insert("if: "),
                    Item::new("disabled_if")
                        .detail("shown but closed when")
                        .insert("disabled_if: "),
                    Item::new("hint")
                        .detail("why it is closed")
                        .insert("hint: \""),
                ],
            };
        }
        self.inline(before)
    }

    fn speakers(&self) -> Vec<Item> {
        let close = if self.after.starts_with("**") {
            ""
        } else {
            "**"
        };
        let names = self.project.cast.iter().map(|character| {
            Item::new(&character.name)
                .detail(&character.id)
                .insert(format!("{}{close}", character.name))
        });
        names.collect()
    }

    /// After `**Name**`.
    fn speech(&self, speaker: &str, rest: &str) -> Vec<Item> {
        let Some((_, inside)) = rest.split_once('(') else {
            return match rest.split_once(':') {
                Some((_, text)) => self.inline(text),
                None => Vec::new(),
            };
        };
        if let Some((_, text)) = inside.split_once("):") {
            return self.inline(text);
        }
        if inside
            .rsplit([',', ' '])
            .next()
            .is_some_and(|word| word.starts_with("voice="))
        {
            return self.assets(AssetKind::Voice);
        }
        let mut items = self.expressions(speaker);
        items.push(Item::new("voice").insert("voice="));
        items
    }

    /// In the text of a line.
    fn inline(&self, before: &str) -> Vec<Item> {
        let Some((_, tag)) = before
            .rsplit_once('{')
            .filter(|(_, tag)| !tag.contains('}'))
        else {
            return Vec::new();
        };
        if before.ends_with(&format!("{{{{{tag}")) {
            return self.variables();
        }
        if let Some((_, action)) = tag.split_once("do:") {
            return self.directive(action.trim_start(), true);
        }
        let close = if self.after.starts_with('}') { "" } else { "}" };
        if tag.strip_prefix("font=").is_some() {
            let fonts = &self.project.theme.typography.fonts;
            let fonts = fonts.keys().map(Item::new);
            return fonts
                .map(|item| {
                    let text = format!("{}{close}", item.label);
                    item.insert(text)
                })
                .collect();
        }
        if let Some(term) = tag.strip_prefix("term:") {
            if term.contains('|') {
                return Vec::new();
            }
            let entries = self.project.glossary.iter().map(|entry| {
                Item::new(&entry.key)
                    .detail(&entry.title)
                    .insert(format!("{}|{}{close}", entry.key, entry.title))
            });
            return entries.collect();
        }
        let tags = [
            ("w", "w", "wait for a click"),
            ("w=", "w=0.5", "pause for a moment"),
            ("speed", "speed=0.5", "until {/speed}"),
            ("size", "size=1.2", "until {/size}"),
            ("color", "color=#f59e0b", "until {/color}"),
            ("b", "b", "bold until {/b}"),
            ("i", "i", "slanted until {/i}"),
            ("font", "font=", "a font of the theme until {/font}"),
            ("shake", "shake", "until {/shake}"),
            ("wave", "wave", "until {/wave}"),
            ("ruby", "ruby:text|reading", "a reading above the text"),
            ("term", "term:", "words the glossary explains"),
            ("do", "do: @", "run a directive when the text gets here"),
        ];
        let tags = tags.map(|(label, text, detail)| {
            // The rest still has to be written.
            let close = match label {
                "do" | "font" | "term" => "",
                _ => close,
            };
            Item::new(label)
                .detail(detail)
                .insert(format!("{text}{close}"))
        });
        let written = |name: &str| {
            let [plain, valued] = [format!("{{{name}}}"), format!("{{{name}=")];
            before.contains(&plain) || before.contains(&valued)
        };
        let closing = ["speed", "size", "color", "font", "b", "i", "shake", "wave"]
            .into_iter()
            .filter(|name| written(name))
            .map(|name| Item::new(format!("/{name}")).insert(format!("/{name}{close}")));
        tags.into_iter().chain(closing).collect()
    }

    fn directives(&self, prefix: &str, in_line: bool) -> Vec<Item> {
        let own = self.project.shorthands.iter().map(|(name, own)| {
            let about = match own.description.is_empty() {
                true => own.usage(name),
                false => own.description.clone(),
            };
            let more = if own.params.is_empty() { "" } else { " " };
            Item::new(format!("{prefix}{name}"))
                .detail(about)
                .insert(format!("{prefix}{name}{more}"))
        });
        let known = DIRECTIVES
            .iter()
            .filter(|(_, example, _)| {
                let in_block = example.is_empty() || card::is_branch(example);
                !(in_line && in_block)
            })
            .map(|(name, example, about)| {
                let more = if example.contains(' ') { " " } else { "" };
                Item::new(format!("{prefix}{name}"))
                    .detail(*about)
                    .insert(format!("{prefix}{name}{more}"))
            });
        own.chain(known).collect()
    }

    /// What is not given yet to a directive of the project's own.
    /// The scenes' labels, by their full names.
    fn every_label(&self) -> Vec<Item> {
        let scenes = self.project.scenes().flat_map(|scene| {
            let labels = scene.ast.labels.iter();
            labels.map(move |label| {
                Item::new(format!("{}#{}", scene.id, label.id))
                    .detail(label.title.clone().unwrap_or_default())
            })
        });
        scenes.collect()
    }

    fn cast(&self) -> Vec<Item> {
        let cast = self.project.cast.iter();
        cast.map(|one| Item::new(&one.id).detail(&one.name))
            .collect()
    }

    /// What a parameter may well be, by how it is asked for.
    fn hinted(&self, hint: &FieldHint) -> Vec<Item> {
        if !hint.options.is_empty() {
            let options = hint.options.iter();
            return options
                .map(|option| {
                    let value = match &option.value {
                        Value::String(text) if text.contains(' ') => literal(option.value.clone()),
                        value => value.to_string(),
                    };
                    Item::new(value).detail(option.label.clone().unwrap_or_default())
                })
                .collect();
        }
        match (hint.control, hint.kind) {
            (_, Some(kind)) => self.assets(kind),
            (Some(Control::Character), _) => self.cast(),
            (Some(Control::Label), _) => self.every_label(),
            (Some(Control::Variable), _) => self.variables(),
            (Some(Control::Switch), _) => ["true", "false"].map(Item::new).into(),
            _ => Vec::new(),
        }
    }

    fn params(&self, name: &str, own: &Shorthand, arguments: &str) -> Vec<Item> {
        let last = arguments.rsplit(' ').next().unwrap_or_default();
        if is_given(last) {
            let fields = self.project.directive_fields.get(name);
            let (param, _) = last.split_once('=').unwrap_or_default();
            let hint = fields.and_then(|fields| fields.get(param));
            return hint.map_or_else(Vec::new, |hint| self.hinted(hint));
        }
        let given = |param: &str| {
            let mut words = arguments.split(' ');
            words.any(|word| word.split_once('=').is_some_and(|(name, _)| name == param))
        };
        let params = own.params.iter().filter(|(param, _)| !given(param));
        params
            .map(|(param, usual)| {
                Item::new(param)
                    .detail(usual.as_ref().map_or("needed".to_owned(), |usual| {
                        format!("{usual}, unless it is given")
                    }))
                    .insert(format!("{param}="))
            })
            .collect()
    }

    fn directive(&self, before: &str, in_line: bool) -> Vec<Item> {
        let Some((name, arguments)) = before.split_once(' ') else {
            return match before.starts_with('@') {
                true => self.directives("", in_line),
                false => Vec::new(),
            };
        };
        let name = name.trim_start_matches('@');
        if in_string(arguments) && name != "call" {
            return Vec::new();
        }
        let open = arguments.rsplit_once("{{");
        if open.is_some_and(|(_, path)| !path.contains("}}")) {
            let close = if self.after.starts_with('}') {
                ""
            } else {
                "}}"
            };
            let close = |item: Item| {
                let text = format!("{}{close}", item.label);
                item.insert(text)
            };
            return self.variables().into_iter().map(close).collect();
        }
        if let Some(own) = self.project.shorthands.get(name) {
            return self.params(name, own, arguments);
        }
        if name == "choice" {
            return ["timeout", "default"]
                .into_iter()
                .filter(|option| !arguments.contains(&format!("{option}=")))
                .filter(|_| !arguments.rsplit(' ').next().is_some_and(is_given))
                .map(|option| {
                    Item::new(option)
                        .detail(match option {
                            "timeout" => "how long the player has",
                            _ => "the option taken when the time is over",
                        })
                        .insert(format!("{option}="))
                })
                .collect();
        }
        let known = DIRECTIVES.iter().find(|(known, _, _)| *known == name);
        let Some(fields) = known
            .and_then(|(_, example, _)| card::read(example, &Shorthands::default()).ok())
            .map(|card| card.fields)
        else {
            return Vec::new();
        };
        let word = arguments.rsplit(' ').next().unwrap_or_default();
        let position = arguments.split_whitespace().count() - usize::from(!word.is_empty());
        match name {
            "set" if position == 1 => {
                return ["=", "+=", "-=", "*="].map(Item::new).into();
            }
            "local" | "random" if position == 1 => return vec![Item::new("=")],
            "local" if position == 0 => return Vec::new(),
            "set" | "local" | "random" if position > 1 => return self.expression(),
            "if" | "elif" | "return" => return self.expression(),
            "jump" => return self.labels(word),
            "call" => return self.call(arguments),
            _ => {}
        }
        if let Some((key, _)) = word.split_once('=') {
            let field = fields.iter().find(|field| *field.key == *key);
            return field.map_or_else(Vec::new, |field| self.values(field, arguments));
        }
        let places: Vec<_> = fields
            .iter()
            .filter(|field| card::is_word(name, &field.key))
            .collect();
        if let Some(field) = places.get(position) {
            if let (FieldKind::Character, Some((character, _))) =
                (&field.kind, word.split_once('/'))
            {
                return self.expressions(character);
            }
            return self.values(field, arguments);
        }
        let options = fields.iter().filter(|field| {
            let written = [format!(" {}=", field.key), format!(" {} ", field.key)];
            !written
                .iter()
                .any(|text| format!(" {arguments}").contains(text))
        });
        options
            .filter_map(|field| {
                let item = Item::new(&*field.key);
                match field.kind {
                    FieldKind::Flag => Some(item.insert(&*field.key)),
                    FieldKind::Text => None,
                    _ if card::is_word(name, &field.key) || field.key == "expression" => None,
                    _ => Some(item.insert(format!("{}=", field.key))),
                }
            })
            .collect()
    }

    fn values(&self, field: &Field, arguments: &str) -> Vec<Item> {
        let names = |names: &[&str]| {
            let names = names.iter().map(|name| Item::new(*name));
            names.collect()
        };
        let named = |names: Vec<&str>, detail: &str| {
            let names = names.into_iter();
            let names = names.map(|name| Item::new(name).detail(detail));
            names.collect::<Vec<_>>()
        };
        let kind = &field.kind;
        match kind {
            FieldKind::Subject { camera } => {
                let cast = self.project.cast.iter();
                let cast = cast.map(|card| Item::new(&card.id).detail(&card.name));
                let props = self.assets(AssetKind::Prop).into_iter();
                let props = props.map(|prop| Item {
                    label: format!("prop:{}", prop.label),
                    ..prop
                });
                let camera = camera.then(|| Item::new("camera"));
                cast.chain(props).chain(camera).collect()
            }
            FieldKind::Keyframes => {
                let own = self.project.animations().keys().map(String::as_str);
                let mut items = named(own.collect(), "an animation of this game");
                items.push(Item::new("stop").detail("ends the one that repeats"));
                items
            }
            FieldKind::Tint => names(&["none"]),
            FieldKind::Asset { asset } => match AssetKind::named(asset) {
                Some(kind) => self.assets(kind),
                None => Vec::new(),
            },
            FieldKind::Character => {
                let mut items: Vec<_> = self
                    .project
                    .cast
                    .iter()
                    .map(|character| Item::new(&character.id).detail(&character.name))
                    .collect();
                items.push(Item::new("all"));
                items
            }
            FieldKind::Expression => {
                let character = arguments.split(['/', ' ']).next().unwrap_or_default();
                self.expressions(character)
            }
            FieldKind::Outfit | FieldKind::Pose => {
                let character = arguments.split(['/', ' ']).next().unwrap_or_default();
                let card = self.project.cast.resolve(character);
                let known = card.map(|card| match kind {
                    FieldKind::Outfit => &card.outfits,
                    _ => &card.poses,
                });
                known.into_iter().flatten().map(Item::new).collect()
            }
            FieldKind::Choice { options } | FieldKind::Animation { options } => {
                let project = self.project;
                let mut items = names(&options[..]);
                let particles = project.particles();
                let own: Vec<&str> = match &*field.key {
                    "transition" => project.transitions().keys().map(String::as_str).collect(),
                    "effect" => {
                        let falls = particles.keys().map(String::as_str);
                        let falls = falls.filter(|name| !options.contains(name));
                        project
                            .effects()
                            .map(|(name, _)| name)
                            .chain(falls)
                            .collect()
                    }
                    _ => Vec::new(),
                };
                items.extend(named(own, "of this game"));
                items
            }
            FieldKind::Bool => names(&["true", "false"]),
            FieldKind::Placement => names(&Slot::ALL.map(Slot::name)),
            FieldKind::Variable => self.variables(),
            FieldKind::Name if arguments.split(' ').count() < 2 => {
                let ids = self.bgs_channels();
                ids.into_iter().map(Item::new).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The names ambient loops were given so far.
    fn bgs_channels(&self) -> BTreeSet<String> {
        let lines = self.project.scenes().flat_map(|scene| scene.source.lines());
        let names = lines.filter_map(|line| line.trim_start().strip_prefix("@bgs "));
        names
            .filter_map(|rest| rest.split_whitespace().next())
            .map(str::to_owned)
            .collect()
    }

    fn assets(&self, kind: AssetKind) -> Vec<Item> {
        let mut keys: BTreeSet<_> = self.project.asset_keys(kind).collect();
        let missing = self
            .report
            .unresolved
            .iter()
            .filter(|asset| asset.kind == kind);
        let mut items = Vec::new();
        for asset in missing {
            keys.remove(&asset.key);
            let detail = asset.description.as_deref().unwrap_or("not made yet");
            items.push(Item::new(&asset.key).detail(detail));
        }
        let files = keys.into_iter().map(|key| {
            let file = self
                .project
                .asset(kind, &key)
                .unwrap_or_default()
                .to_owned();
            Item::new(key).detail(file)
        });
        files.chain(items).collect()
    }

    fn expressions(&self, character: &str) -> Vec<Item> {
        let Some(character) = self.project.cast.resolve(character) else {
            return Vec::new();
        };
        let keys = character.expressions.keys().map(|key| {
            let sprite = self.project.sprite(&character.id, key, Dress::default());
            let sprite = sprite.unwrap_or_default();
            let detail = sprite.layers.first().cloned().or(sprite.description);
            Item::new(key).detail(detail.unwrap_or_default())
        });
        keys.collect()
    }

    fn variables(&self) -> Vec<Item> {
        let manifest = &self.project.manifest;
        let paths = manifest.variable_paths().map(|path| {
            let detail = manifest.variable_type(&path).map(|kind| kind.to_string());
            Item::new(path).detail(detail.unwrap_or_default())
        });
        paths.collect()
    }

    fn expression(&self) -> Vec<Item> {
        let mut items = self.variables();
        items.extend(self.locals().into_iter().map(Item::new));
        items.extend(["true", "false"].map(Item::new));
        items
    }

    /// The values of a call that this scene names: those it sets, and those it
    /// reads because a call gives them.
    fn locals(&self) -> BTreeSet<String> {
        let source = self.scene.map_or("", |scene| &scene.source);
        let name = |rest: &str| {
            let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'));
            let name = &rest[..end.unwrap_or(rest.len())];
            (!name.is_empty()).then(|| format!("local.{name}"))
        };
        let set = source.split("@local ").skip(1);
        let read = source.split("local.").skip(1);
        set.chain(read).filter_map(name).collect()
    }

    /// The labels of this scene as `#label`, and the scenes.
    fn labels(&self, word: &str) -> Vec<Item> {
        let of = |scene: &Scene, prefix: &str| -> Vec<Item> {
            let labels = scene.ast.labels.iter().map(|label| {
                Item::new(format!("{prefix}{}", label.id))
                    .detail(label.title.clone().unwrap_or_default())
            });
            labels.collect()
        };
        if let Some((scene, _)) = word.split_once('#') {
            let scene = match scene.is_empty() {
                true => self.scene,
                false => self.project.scene(scene),
            };
            return scene.map_or_else(Vec::new, |scene| of(scene, ""));
        }
        let mut items = self.scene.map_or_else(Vec::new, |scene| of(scene, "#"));
        items.extend(self.project.scenes().map(|scene| {
            Item::new(&scene.id)
                .detail(scene.title())
                .insert(format!("{}#", scene.id))
        }));
        items
    }

    /// What an argument may well be, by what it is declared as. `before` is what
    /// is written of it.
    fn argument(&self, arg: &ArgSpec, before: &str) -> Vec<Item> {
        // Everything but numbers is in quotes, which may be there already.
        let open = before.trim_start().starts_with('"');
        let quoted = |mut item: Item| {
            if !open {
                item.insert_text = Some(literal(Value::String(item.label.clone())));
            }
            item
        };
        let hint = arg.editor.as_ref();
        let options = hint.map_or(&[][..], |hint| &hint.options);
        if !options.is_empty() && arg.field_type != FieldType::List {
            let options = options.iter().map(|option| {
                let item = Item::new(option.value.to_string());
                let item = item.detail(option.label.clone().unwrap_or_default());
                match option.value {
                    Value::String(_) => quoted(item),
                    _ => item,
                }
            });
            return options.collect();
        }
        let items = match (arg.field_type, arg.kind) {
            (FieldType::Asset, Some(kind)) => self.assets(kind),
            (FieldType::Character, _) => self.cast(),
            (FieldType::Label, _) => self.every_label(),
            _ => match arg.collection() {
                Some(collection) => self.records(collection),
                None => Vec::new(),
            },
        };
        items.into_iter().map(quoted).collect()
    }

    /// The records of a collection, by their ids.
    fn records(&self, collection: &str) -> Vec<Item> {
        let known = self.project.collections.get(collection);
        let records = known.into_iter().flat_map(|known| {
            let records = known.records.iter();
            records.map(|record| Item::new(&record.id).detail(known.title(record)))
        });
        records.collect()
    }

    fn call(&self, before: &str) -> Vec<Item> {
        let calls = &self.project.extensions.calls;
        if in_string(before) {
            // What is in quotes is one argument from its beginning on.
            let (written, value) = before.split_at(before.rfind('"').unwrap_or_default());
            let known = written.split_once('(').and_then(|(target, _)| {
                let name = written.trim_end().strip_suffix('=')?;
                let name = name.rsplit(['(', ',']).next()?.trim();
                calls.get(target.trim())?.args_schema.get(name)
            });
            return known.map_or_else(Vec::new, |arg| self.argument(arg, value));
        }
        if before.contains("->") {
            return self.variables();
        }
        if before.contains('#') && !before.contains('(') {
            return self.labels(before.trim_start());
        }
        if let Some((target, arguments)) = before.split_once('(') {
            if target.contains('#') {
                return self.expression();
            }
            let Some(spec) = calls.get(target.trim()) else {
                return Vec::new();
            };
            let last = arguments.rsplit(',').next().unwrap_or_default();
            if let Some((name, value)) = last.split_once('=') {
                let known = spec.args_schema.get(name.trim());
                let mut items = known.map_or_else(Vec::new, |arg| self.argument(arg, value));
                items.extend(self.expression());
                return items;
            }
            let arguments = spec.args_schema.iter().map(|(name, argument)| {
                let hint = argument.editor.as_ref();
                let label = hint.and_then(|hint| hint.label.as_deref());
                let is = argument.field_type.as_str();
                let detail = label.map_or(is.to_owned(), |label| format!("{label} · {is}"));
                Item::new(name).detail(detail).insert(format!("{name}="))
            });
            return arguments.collect();
        }
        // The editor's words end at a colon.
        let prefix = before.trim_start().split_once(':').map(|(kind, _)| kind);
        let targets = calls.iter().filter_map(|(target, spec)| {
            let label = match prefix {
                Some(prefix) => target.strip_prefix(prefix)?.strip_prefix(':')?,
                None => target,
            };
            Some(
                Item::new(label)
                    .detail(spec.name.as_ref().unwrap_or(&spec.module))
                    .insert(format!("{label}(")),
            )
        });
        let labels = prefix.is_none().then(|| self.labels(before));
        targets.chain(labels.into_iter().flatten()).collect()
    }
}

/// Whether `word` is a parameter whose value is being written.
fn is_given(word: &str) -> bool {
    word.contains('=')
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuroko_project::{MemorySource, check};

    const SCENE: &str =
        "## start\n\n@bg school \"A room\"\n@bgs air wind\n\n**Rin**: Hi.\n\n## later | Later on\n";

    fn at(line: &str) -> Vec<String> {
        let source = MemorySource::new()
            .with(
                "kuroko.json",
                r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a",
                    "variables": { "rin.love": { "type": "int", "default": 0 } } }"#,
            )
            .with("characters/rin.yaml", "id: rin\nname: Rin\nexpressions: { smile: { placeholder: x } }\n")
            .with(
                "ui/extensions.json",
                r#"{ "calls": { "ui:Name": { "kind": "ui", "module": "./Name.tsx", "args_schema": { "size": { "type": "int" } } } },
                    "components": ["./Tuner.json"] }"#,
            )
            .with(
                "ui/Tuner.json",
                r#"{ "id": "ui:Tuner", "kind": "ui", "name": "The radio", "module": "./Tuner.tsx", "args_schema": {
                    "band": { "type": "string", "editor": { "label": "Band", "options": ["long", { "value": "short", "label": "Short wave" }] } },
                    "cover": { "type": "asset", "kind": "bg", "optional": true },
                    "guest": { "type": "character", "optional": true } } }"#,
            )
            .with(
                "directives.yaml",
                "beat:\n  description: The heart\n  params: { how: 0.5, who: }\n  do: [\"@fx {how}\"]\npaint:\n  params: { over:, who: rin }\n  fields: { over: { control: image, kind: bg }, who: { control: character } }\n  do: [\"@bg {over}\"]\n",
            )
            .with("theme.json", r#"{ "typography": { "fonts": { "hand": "mono" } } }"#)
            .with("glossary/mill.md", "# The old mill\n\nIt stands still.\n")
            .with("scenes/a.scene.md", SCENE)
            .with("scenes/b.scene.md", "## end\n")
            .with_asset("assets/bg/hill.png")
            .with_asset("assets/audio/voice/v1.ogg");
        let loaded = Project::load(&source).expect("a game");
        let report = check(&loaded);
        let text = format!("{SCENE}\n{line}");
        let place = Position::of(&text, text.len());
        let items = complete(&loaded.project, &report, "scenes/a.scene.md", &text, place);
        items
            .into_iter()
            .map(|item| item.insert_text.unwrap_or(item.label))
            .collect()
    }

    #[test]
    fn directives_and_their_values() {
        assert!(at("@s").contains(&"show ".to_owned()));
        assert_eq!(at("@bg "), ["hill", "school"]);
        assert_eq!(at("@bg hill transition=di")[1], "dissolve");
        assert_eq!(at("@bg hill w"), ["transition=", "wait"]);
        assert_eq!(at("@bg hill wait "), ["transition="]);
        assert_eq!(at("@show "), ["rin", "all"]);
        assert_eq!(at("@show rin/"), ["smile"]);
        assert_eq!(at("@show rin at=").len(), 7);
        assert!(at("@bg hill \"a ").is_empty());
        assert_eq!(at("@bgs "), ["air"]);
        assert_eq!(at("@stop "), ["bgm", "bgs", "se", "voice", "all"]);
        assert_eq!(at("@animate "), ["rin", "camera"]);
        assert_eq!(at("@animate rin "), ["stop"]);
        assert_eq!(at("@fx glitch on="), ["rin"]);
        assert_eq!(at("@bg street_{{"), ["rin.love}}"]);
        assert_eq!(at("@show rin/{{ri"), ["rin.love}}"]);
        assert_eq!(at("@bg {{rin.love}} w"), ["transition=", "wait"]);
    }

    #[test]
    fn variables_labels_and_calls() {
        assert_eq!(at("@set "), ["rin.love"]);
        assert_eq!(at("@set rin.love "), ["=", "+=", "-=", "*="]);
        assert_eq!(at("@set rin.love += "), ["rin.love", "true", "false"]);
        assert_eq!(at("@if rin.love > 1 && "), ["rin.love", "true", "false"]);
        assert_eq!(at("@jump "), ["#start", "#later", "a#", "b#"]);
        assert_eq!(at("@jump #"), ["start", "later"]);
        assert_eq!(at("@jump b#"), ["end"]);
        assert_eq!(
            at("@call "),
            ["ui:Name(", "ui:Tuner(", "#start", "#later", "a#", "b#"]
        );
        assert_eq!(at("@call #"), ["start", "later"]);
        assert_eq!(at("@call ui:"), ["Name(", "Tuner("]);
        assert_eq!(at("@call ui:Name("), ["size="]);
        assert_eq!(at("@call ui:Name() -> "), ["rin.love"]);
    }

    #[test]
    fn what_the_project_brings_itself() {
        assert_eq!(at("@")[0], "beat ");
        assert_eq!(at("@beat "), ["how=", "who="]);
        assert_eq!(at("@beat how=1 "), ["who="]);
        assert!(at("@beat how=").is_empty());
        assert_eq!(at("**Rin**: Hi {font="), ["hand}"]);
        assert_eq!(at("**Rin**: Hi {term:"), ["mill|The old mill}"]);
        assert!(at("**Rin**: Hi {b}x{").contains(&"/b}".to_owned()));
        assert!(!at("**Rin**: Hi {").contains(&"/b}".to_owned()));
    }

    #[test]
    fn what_a_component_asks_for() {
        assert!(at("@call ").contains(&"ui:Tuner(".to_owned()));
        assert_eq!(at("@call ui:Tuner("), ["band=", "cover=", "guest="]);
        assert_eq!(at("@call ui:Tuner(band=")[..2], ["\"long\"", "\"short\""]);
        assert_eq!(at("@call ui:Tuner(band=\"")[..2], ["long", "short"]);
        assert!(at("@call ui:Tuner(band=\"long\", note=\"a, ").is_empty());
        assert_eq!(at("@call ui:Tuner(cover=")[..2], ["\"hill\"", "\"school\""]);
        let all = at("@call ui:Tuner(band=\"long\", guest=");
        assert_eq!(all[..2], ["\"rin\"", "rin.love"]);
        assert_eq!(at("@paint over="), ["hill", "school"]);
        assert_eq!(at("@paint over=hill who="), ["rin"]);
    }

    #[test]
    fn calls_and_chance() {
        assert_eq!(at("@random "), ["rin.love"]);
        assert_eq!(at("@random rin.love "), ["="]);
        assert_eq!(at("@return "), ["rin.love", "true", "false"]);
        assert_eq!(at("@choice "), ["timeout=", "default="]);
        assert_eq!(at("@choice timeout=5s "), ["default="]);
        assert!(at("@choice timeout=").is_empty());
    }

    #[test]
    fn lines_and_options() {
        assert_eq!(at("**R"), ["Rin**"]);
        assert_eq!(at("**Rin** ("), ["smile", "voice="]);
        assert_eq!(at("**Rin** (smile, voice="), ["v1"]);
        assert_eq!(at("**Rin**: Hi {{"), ["rin.love"]);
        assert!(at("**Rin**: Hi {").contains(&"w=0.5}".to_owned()));
        assert!(at("**Rin**: Hi {wave}x{").contains(&"/wave}".to_owned()));
        assert!(at("**Rin**: Hi there").is_empty());
        assert_eq!(at("- Go ["), ["if: ", "disabled_if: ", "hint: \""]);
        assert_eq!(at("- Go [if: "), ["rin.love", "true", "false"]);
        assert_eq!(at("- Go -> @set rin.love = 1; @jump #"), ["start", "later"]);
        assert!(at("- Go -> @").contains(&"jump ".to_owned()));
        assert!(!at("- Go -> @").contains(&"if ".to_owned()));
    }
}
