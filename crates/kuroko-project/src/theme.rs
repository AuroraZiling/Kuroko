//! `theme.json`: zero-code skinning and the built-in HUD.

use kuroko_script::{Code, Diagnostic, Expr, diagnostic::did_you_mean, parse_expr};
use serde::{Deserialize, Serialize};

use crate::{character::is_hex_color, data::DataFile};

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
}

/// Dialogue typography; an absent value comes from the preset.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
#[allow(missing_docs)]
pub struct Typography {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dialogue_font_size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_height: Option<f64>,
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
    pub font_family: String,
    pub dialogue_font_size: f64,
    pub line_height: f64,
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
        ResolvedTheme {
            preset: name.to_owned(),
            dialogue_bg: or(&self.tokens.dialogue_bg, bg),
            dialogue_text: or(&self.tokens.dialogue_text, text),
            nameplate_bg: or(&self.tokens.nameplate_bg, nameplate),
            radius_px: self.tokens.radius_px.unwrap_or(radius),
            backdrop_blur_px: self.tokens.backdrop_blur_px.unwrap_or(blur),
            font_family: or(&self.typography.font_family, "sans"),
            dialogue_font_size: self.typography.dialogue_font_size.unwrap_or(22.0),
            line_height: self.typography.line_height.unwrap_or(1.6),
            accent,
        }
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
        for (key, value) in [
            ("accent", &tokens.accent),
            ("dialogue_bg", &tokens.dialogue_bg),
            ("dialogue_text", &tokens.dialogue_text),
            ("nameplate_bg", &tokens.nameplate_bg),
        ] {
            if let Some(value) = value.as_ref().filter(|value| !is_color(value)) {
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
            ("line_height", self.typography.line_height, 0.8, 4.0),
        ] {
            if value.is_some_and(|value| !(min..=max).contains(&value)) {
                report(key, format!("`{key}` is between {min} and {max}"));
            }
        }
    }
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
