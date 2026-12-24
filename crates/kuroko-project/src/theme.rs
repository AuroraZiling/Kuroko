//! `theme.json`: zero-code skinning and the built-in HUD.

use std::collections::BTreeMap;

use kuroko_script::{Code, Diagnostic, Expr, diagnostic::did_you_mean, parse_expr};
use serde::{Deserialize, Serialize};

use crate::{
    assets::AssetKind,
    character::{is_hex_color, is_id},
    data::DataFile,
    project::Project,
    screens::ScreenLayout,
};

/// The theme file.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Theme {
    /// The preset the tokens override, one of [`PRESETS`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// Overridden design tokens.
    pub tokens: ThemeTokens,
    /// Overridden typography.
    pub typography: Typography,
    /// Overridden colors of the menus.
    #[serde(skip_serializing_if = "is_default")]
    pub menu: MenuColors,
    /// Where the dialogue box stands.
    #[serde(skip_serializing_if = "is_default")]
    pub dialogue: DialogueLayout,
    /// Pictures in place of the drawn boxes.
    #[serde(skip_serializing_if = "is_default")]
    pub boxes: Boxes,
    /// Where the parts of the screens are.
    #[serde(skip_serializing_if = "is_default")]
    pub layout: ScreenLayout,
    /// What the interface sounds like; it is silent without them.
    #[serde(skip_serializing_if = "is_default")]
    pub sounds: Sounds,
    /// The built-in HUD.
    pub hud: Hud,
}

/// Design tokens; an absent one comes from the preset.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[allow(missing_docs)]
pub struct ThemeTokens {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dialogue_bg: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dialogue_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nameplate_bg: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius_px: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backdrop_blur_px: Option<f64>,
    /// The color of lines read before and of options chosen before; without
    /// it they look like all others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_text: Option<String>,
    /// The game's name on the title screen; light without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_text: Option<String>,
    /// Under the options of a menu in the story; as the dialogue box without
    /// it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice_bg: Option<String>,
    /// The options' words; as what is said without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice_text: Option<String>,
}

/// Dialogue typography; an absent value comes from the preset.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[allow(missing_docs)]
pub struct Typography {
    /// `sans`, `serif`, `mono`, a family the player's device has, or a font
    /// file of the project, such as `assets/fonts/Lora.ttf`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    /// The same for the game's title and the headings; without it they are in
    /// `font_family`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_font_family: Option<String>,
    /// How large the game's name is on the title screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_font_size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dialogue_font_size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_height: Option<f64>,
    /// The fonts the player can choose for the story besides `font_family`,
    /// written as it is.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reader_fonts: Vec<String>,
    /// The fonts scripts set words in with `{font=<name>}`, by name, each
    /// written as `font_family` is.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub fonts: BTreeMap<String, String>,
    /// A shadow under what is said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<TextShadow>,
    /// Light around what is said, in the place of a shadow.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<TextGlow>,
    /// A line around the letters of what is said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline: Option<TextOutline>,
}

/// A shadow under text, in points of the interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextShadow {
    /// Its color.
    pub color: String,
    /// How far it lies to the right.
    #[serde(default)]
    pub x: f64,
    /// How far it lies below.
    #[serde(default = "shadow_offset")]
    pub y: f64,
    /// How soft it is.
    #[serde(default = "shadow_blur")]
    pub blur: f64,
}

fn shadow_offset() -> f64 {
    1.0
}

fn shadow_blur() -> f64 {
    3.0
}

/// Light around text, in points of the interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextGlow {
    /// Its color.
    pub color: String,
    /// How far it reaches.
    #[serde(default = "glow_blur")]
    pub blur: f64,
}

fn glow_blur() -> f64 {
    8.0
}

/// A line around letters, in points of the interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextOutline {
    /// Its color.
    pub color: String,
    /// How wide it is.
    #[serde(default = "outline_width")]
    pub width: f64,
}

fn outline_width() -> f64 {
    1.5
}

/// The sounds of the interface: each a sound effect of the project, as `@se`
/// names one. One that is absent makes no sound.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Sounds {
    /// The pointer or the keyboard comes to a control.
    #[serde(rename = "move", skip_serializing_if = "Option::is_none")]
    pub over: Option<String>,
    /// A control is pressed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub press: Option<String>,
    /// The menu or a question opens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<String>,
    /// It closes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub close: Option<String>,
}

impl Sounds {
    fn each(&self) -> [&Option<String>; 4] {
        [&self.over, &self.press, &self.open, &self.close]
    }

    fn each_mut(&mut self) -> [&mut Option<String>; 4] {
        [
            &mut self.over,
            &mut self.press,
            &mut self.open,
            &mut self.close,
        ]
    }
}

/// The colors of the title screen's pages; an absent one comes from the preset.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[allow(missing_docs)]
pub struct MenuColors {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub foreground: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted_foreground: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<String>,
    /// A picture of the project behind the pages, over the whole window:
    /// `assets/ui/desk.png`, or `desk`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
}

/// Where the dialogue box stands and how large it is.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct DialogueLayout {
    /// At the foot of the stage, in its middle or at its top.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<DialoguePosition>,
    /// How wide it is at most, in points of a window 1280 wide.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width_px: Option<f64>,
    /// How many lines of text it always has room for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines: Option<f64>,
    /// The face of who speaks, for characters whose card has one.
    #[serde(skip_serializing_if = "is_default")]
    pub face: FaceLayout,
}

/// Where the face of who speaks is, and how large.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct FaceLayout {
    /// The side of the text it is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<FaceSide>,
    /// Its height and width, in points of a window 1280 wide.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_px: Option<f64>,
}

/// A side of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[allow(missing_docs)]
pub enum FaceSide {
    #[default]
    Left,
    Right,
}

/// A height of the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[allow(missing_docs)]
pub enum DialoguePosition {
    #[default]
    Bottom,
    Center,
    Top,
}

/// The boxes that can be a picture.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Boxes {
    /// Under what is said.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dialogue: Option<BoxImage>,
    /// Under the speaker's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nameplate: Option<BoxImage>,
    /// Under each option of a menu.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice: Option<BoxImage>,
    /// Under each of what the title screen offers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub button: Option<BoxImage>,
    /// In the place of the game's name on the title screen: a picture of the
    /// project, `assets/ui/logo.png` or `logo`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
}

impl Boxes {
    fn stretched(&self) -> impl Iterator<Item = &BoxImage> {
        let boxes = [&self.dialogue, &self.nameplate, &self.choice, &self.button];
        boxes.into_iter().flatten()
    }
}

/// A picture that takes the size of its box.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoxImage {
    /// A picture of the project: `assets/ui/box.png`, or `box`.
    pub image: String,
    /// How much of each edge of the picture is not stretched, in its pixels.
    #[serde(default)]
    pub slice_px: f64,
    /// How wide those edges are shown; `slice_px` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge_px: Option<f64>,
}

/// The built-in heads-up display.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Hud {
    /// Whether the HUD is shown at all.
    pub enabled: bool,
    /// The corner it sits in.
    pub position: HudPosition,
    /// What it shows.
    pub items: Vec<HudItem>,
}

/// A corner of the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[allow(missing_docs)]
pub enum HudPosition {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

/// One labeled value of the HUD.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HudItem {
    /// The label.
    pub label: String,
    /// A safe expression over the story's variables.
    pub expr: String,
}

/// A theme with every value filled in.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[allow(missing_docs)]
pub struct ResolvedTheme {
    pub preset: String,
    pub accent: String,
    pub dialogue_bg: String,
    pub dialogue_text: String,
    pub nameplate_bg: String,
    pub radius_px: f64,
    pub backdrop_blur_px: f64,
    /// A family, or the path of a font file of the project.
    pub font_family: String,
    /// The same for headings.
    pub title_font_family: String,
    pub dialogue_font_size: f64,
    pub line_height: f64,
    /// Other families or font files the player can choose for the story.
    pub reader_fonts: Vec<String>,
    /// Families or font files that scripts set words in, by name.
    pub fonts: BTreeMap<String, String>,
    pub shadow: Option<TextShadow>,
    pub glow: Option<TextGlow>,
    pub outline: Option<TextOutline>,
    /// The color of what was read or chosen before, where it has one.
    pub read_text: Option<String>,
    /// The color of the game's name on the title screen, where it has one.
    pub title_text: Option<String>,
    /// How large it is, where the theme says so.
    pub title_font_size: Option<f64>,
    /// Under the options of a menu, where they have a color of their own.
    pub choice_bg: Option<String>,
    /// Their words, where they have one.
    pub choice_text: Option<String>,
    /// What the menus have otherwise than the preset.
    pub menu: MenuColors,
    pub dialogue_position: DialoguePosition,
    pub dialogue_width_px: f64,
    pub dialogue_lines: f64,
    pub face_side: FaceSide,
    pub face_size_px: f64,
    pub boxes: Boxes,
    /// Where the parts of the screens are, for those the theme moves.
    pub layout: ScreenLayout,
    pub sounds: Sounds,
}

/// A preset: name, accent, dialogue background and text, nameplate, radius, blur.
type Preset = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    f64,
    f64,
);

/// The family that stands in for a font file which is not there.
const PLAIN_FONT: &str = "sans";

/// How large the face of who speaks is.
const FACE_SIZE: f64 = 132.0;

/// The names of the built-in presets; the first is the default.
pub const PRESETS: [&str; 4] = ["glass-light", "noir-suspense", "paper-novel", "cyber-neon"];

const PRESET_VALUES: [Preset; 4] = [
    (
        "glass-light",
        "#ec4899",
        "rgba(18, 18, 24, 0.78)",
        "#f8fafc",
        "#ec4899",
        14.0,
        16.0,
    ),
    (
        "noir-suspense",
        "#dc2626",
        "rgba(8, 8, 10, 0.92)",
        "#e7e5e4",
        "#292524",
        2.0,
        0.0,
    ),
    (
        "paper-novel",
        "#9a3412",
        "rgba(250, 244, 230, 0.95)",
        "#292524",
        "#9a3412",
        6.0,
        0.0,
    ),
    (
        "cyber-neon",
        "#22d3ee",
        "rgba(10, 8, 32, 0.80)",
        "#e0f2fe",
        "#7c3aed",
        4.0,
        12.0,
    ),
];

impl Theme {
    /// The theme with the preset's values wherever the file sets none.
    pub fn resolve(&self) -> ResolvedTheme {
        let name = self.preset.as_deref().unwrap_or(PRESETS[0]);
        let (name, accent, bg, text, nameplate, radius, blur) = PRESET_VALUES
            .into_iter()
            .find(|preset| preset.0 == name)
            .unwrap_or(PRESET_VALUES[0]);
        let or = |value: &Option<String>, default: &str| {
            value.clone().unwrap_or_else(|| default.to_owned())
        };
        let accent = or(&self.tokens.accent, accent);
        let font_family = or(&self.typography.font_family, PLAIN_FONT);
        let dialogue = &self.dialogue;
        ResolvedTheme {
            preset: name.to_owned(),
            dialogue_bg: or(&self.tokens.dialogue_bg, bg),
            dialogue_text: or(&self.tokens.dialogue_text, text),
            nameplate_bg: or(&self.tokens.nameplate_bg, nameplate),
            radius_px: self.tokens.radius_px.unwrap_or(radius),
            backdrop_blur_px: self.tokens.backdrop_blur_px.unwrap_or(blur),
            title_font_family: or(&self.typography.title_font_family, &font_family),
            font_family,
            dialogue_font_size: self.typography.dialogue_font_size.unwrap_or(22.0),
            line_height: self.typography.line_height.unwrap_or(1.6),
            reader_fonts: self.typography.reader_fonts.clone(),
            fonts: self.typography.fonts.clone(),
            shadow: self.typography.shadow.clone(),
            glow: self.typography.glow.clone(),
            outline: self.typography.outline.clone(),
            read_text: self.tokens.read_text.clone(),
            title_text: self.tokens.title_text.clone(),
            title_font_size: self.typography.title_font_size,
            choice_bg: self.tokens.choice_bg.clone(),
            choice_text: self.tokens.choice_text.clone(),
            menu: self.menu.clone(),
            dialogue_position: dialogue.position.unwrap_or_default(),
            dialogue_width_px: dialogue.width_px.unwrap_or(1160.0),
            dialogue_lines: dialogue.lines.unwrap_or(3.0),
            face_side: dialogue.face.side.unwrap_or_default(),
            face_size_px: dialogue.face.size_px.unwrap_or(FACE_SIZE),
            boxes: self.boxes.clone(),
            layout: self.layout.clone(),
            sounds: self.sounds.clone(),
            accent,
        }
    }

    /// The files of the project the theme names: what each is for, as it is
    /// written.
    pub fn assets(&self) -> impl Iterator<Item = (AssetKind, &str)> {
        let fonts = [
            &self.typography.font_family,
            &self.typography.title_font_family,
        ];
        let fonts = fonts.into_iter().flatten();
        let fonts = fonts.chain(&self.typography.reader_fonts);
        let fonts = fonts.chain(self.typography.fonts.values());
        let sounds = self.sounds.each().into_iter().flatten();
        let pictures = [&self.boxes.logo, &self.menu.picture];
        let pictures = pictures.into_iter().flatten().map(String::as_str);
        let boxes = self.boxes.stretched().map(|shown| shown.image.as_str());
        fonts
            .filter(|name| is_font_file(name))
            .map(|name| (AssetKind::Font, name.as_str()))
            .chain(boxes.chain(pictures).map(|image| (AssetKind::Ui, image)))
            .chain(sounds.map(|sound| (AssetKind::Se, sound.as_str())))
    }

    pub(crate) fn validate(&self, file: &DataFile, diagnostics: &mut Vec<Diagnostic>) {
        let mut report = |key: &str, message: String| {
            diagnostics.push(file.at_key(Code::Syntax, key, message));
        };
        if let Some(preset) = &self.preset
            && !PRESETS.contains(&preset.as_str())
        {
            let hint = did_you_mean(preset, PRESETS).map_or_else(
                || PRESETS.join(", "),
                |known| format!("did you mean `{known}`?"),
            );
            report("preset", format!("unknown preset `{preset}` ({hint})"));
        }
        let tokens = &self.tokens;
        let Typography {
            shadow,
            glow,
            outline,
            ..
        } = &self.typography;
        let effects = [
            ("shadow", shadow.as_ref().map(|shadow| &shadow.color)),
            ("glow", glow.as_ref().map(|glow| &glow.color)),
            ("outline", outline.as_ref().map(|outline| &outline.color)),
        ];
        for (key, value) in [
            ("read_text", &tokens.read_text),
            ("accent", &tokens.accent),
            ("dialogue_bg", &tokens.dialogue_bg),
            ("dialogue_text", &tokens.dialogue_text),
            ("nameplate_bg", &tokens.nameplate_bg),
            ("title_text", &tokens.title_text),
            ("choice_bg", &tokens.choice_bg),
            ("choice_text", &tokens.choice_text),
            ("background", &self.menu.background),
            ("foreground", &self.menu.foreground),
            ("card", &self.menu.card),
            ("muted", &self.menu.muted),
            ("muted_foreground", &self.menu.muted_foreground),
            ("border", &self.menu.border),
        ]
        .map(|(key, value)| (key, value.as_ref()))
        .into_iter()
        .chain(effects)
        {
            if let Some(value) = value.filter(|value| !is_color(value)) {
                report(
                    key,
                    format!("`{value}` is neither `#rrggbb` nor `rgba(r, g, b, a)`"),
                );
            }
        }
        for (key, value, min, max) in [
            ("radius_px", tokens.radius_px, 0.0, 200.0),
            ("backdrop_blur_px", tokens.backdrop_blur_px, 0.0, 200.0),
            (
                "dialogue_font_size",
                self.typography.dialogue_font_size,
                8.0,
                96.0,
            ),
            (
                "title_font_size",
                self.typography.title_font_size,
                12.0,
                200.0,
            ),
            ("line_height", self.typography.line_height, 0.8, 4.0),
            ("width_px", self.dialogue.width_px, 240.0, 2400.0),
            ("lines", self.dialogue.lines, 1.0, 12.0),
            ("size_px", self.dialogue.face.size_px, 32.0, 480.0),
        ] {
            if value.is_some_and(|value| !(min..=max).contains(&value)) {
                report(key, format!("`{key}` is between {min} and {max}"));
            }
        }
        for (key, value, min, max) in [
            (
                "shadow",
                shadow.as_ref().map(|shadow| shadow.x),
                -40.0,
                40.0,
            ),
            (
                "shadow",
                shadow.as_ref().map(|shadow| shadow.y),
                -40.0,
                40.0,
            ),
            (
                "shadow",
                shadow.as_ref().map(|shadow| shadow.blur),
                0.0,
                40.0,
            ),
            ("glow", glow.as_ref().map(|glow| glow.blur), 0.0, 40.0),
            ("outline", outline.as_ref().map(|line| line.width), 0.5, 6.0),
        ] {
            if value.is_some_and(|value| !(min..=max).contains(&value)) {
                report(
                    key,
                    format!("a length of `{key}` is between {min} and {max}"),
                );
            }
        }
        for name in self.typography.fonts.keys().filter(|name| !is_id(name)) {
            report(name, format!("`{name}` is not a valid name"));
        }
        if shadow.is_some() && glow.is_some() {
            let message = "text has a shadow or a glow, not both: the glow is left out";
            report("glow", message.to_owned());
        }
        for (key, message) in self.layout.wrong() {
            report(key, message);
        }
        for shown in self.boxes.stretched() {
            for (key, value, max) in [
                ("slice_px", Some(shown.slice_px), 2000.0),
                ("edge_px", shown.edge_px, 400.0),
            ] {
                if value.is_some_and(|value| !(0.0..=max).contains(&value)) {
                    report(key, format!("`{key}` is between 0 and {max}"));
                }
            }
        }
    }
}

impl Project {
    /// The game's look: its theme with every value filled in and every name
    /// of a file replaced by its path. What is not there yet is left out, so
    /// that the preset's own stands in.
    pub fn look(&self) -> ResolvedTheme {
        let mut look = self.theme.resolve();
        for (family, instead) in [
            (&mut look.title_font_family, None),
            (&mut look.font_family, Some(PLAIN_FONT)),
        ] {
            if is_font_file(family) {
                let file = self.asset(AssetKind::Font, family).or(instead);
                *family = file.unwrap_or_default().to_owned();
            }
        }
        if look.title_font_family.is_empty() {
            look.title_font_family.clone_from(&look.font_family);
        }
        let there = |family: String| match is_font_file(&family) {
            true => self.asset(AssetKind::Font, &family).map(str::to_owned),
            false => Some(family),
        };
        look.reader_fonts = look.reader_fonts.into_iter().filter_map(there).collect();
        // Words in a font that is not there are in that of the others.
        let fonts = look.fonts.into_iter();
        let fonts = fonts.filter_map(|(name, family)| Some((name, there(family)?)));
        look.fonts = fonts.collect();
        if look.shadow.is_some() {
            look.glow = None;
        }
        for sound in look.sounds.each_mut() {
            let file = sound.take();
            let file = file.and_then(|key| self.asset(AssetKind::Se, &key));
            *sound = file.map(str::to_owned);
        }
        let boxes = &mut look.boxes;
        for place in [
            &mut boxes.dialogue,
            &mut boxes.nameplate,
            &mut boxes.choice,
            &mut boxes.button,
        ] {
            *place = place.take().and_then(|shown| {
                let image = self.asset(AssetKind::Ui, &shown.image)?.to_owned();
                Some(BoxImage { image, ..shown })
            });
        }
        for place in [&mut boxes.logo, &mut look.menu.picture] {
            let file = place.take();
            let file = file.and_then(|image| self.asset(AssetKind::Ui, &image));
            *place = file.map(str::to_owned);
        }
        look
    }
}

/// Whether `family` names a file, not a family.
fn is_font_file(family: &str) -> bool {
    let extension = family.rsplit_once('.').map(|(_, extension)| extension);
    extension.is_some_and(|extension| AssetKind::Font.extensions().contains(&extension))
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

impl HudItem {
    /// The item's expression, or a diagnostic in `theme.json`.
    pub(crate) fn parse(&self, file: &DataFile) -> Result<Expr, Diagnostic> {
        parse_expr(&self.expr, 0).map_err(|error| {
            let message = format!("in the HUD's `{}`: {error}", self.label);
            file.at_key(Code::Syntax, &self.expr, message)
        })
    }
}

fn is_color(text: &str) -> bool {
    if is_hex_color(text) {
        return true;
    }
    let arguments = |name: &str| text.strip_prefix(name)?.strip_suffix(')');
    let (parts, count) = match (arguments("rgba("), arguments("rgb(")) {
        (Some(parts), _) => (parts, 4),
        (_, Some(parts)) => (parts, 3),
        _ => return false,
    };
    let values: Vec<Option<f64>> = parts
        .split(',')
        .map(|part| part.trim().parse().ok())
        .collect();
    values.len() == count
        && values.iter().enumerate().all(|(i, value)| {
            let max = if i == 3 { 1.0 } else { 255.0 };
            value.is_some_and(|value| (0.0..=max).contains(&value))
        })
}
