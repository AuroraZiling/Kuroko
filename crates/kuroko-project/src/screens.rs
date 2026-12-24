//! Where the parts of the player's screens are: `layout` in `theme.json`.

use serde::{Deserialize, Serialize};

/// Where the parts of the player's screens are. One that is absent is where the
/// player has it by itself.
///
/// It is made in a window of 1280 × 720 points. In a larger one the parts are
/// drawn larger, in one of another shape they keep to their anchors, and in an
/// upright one the distances shrink and what would lie over another part goes
/// under it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ScreenLayout {
    /// The game's name on the title screen, or its logo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<ScreenPart>,
    /// What the title screen offers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_menu: Option<ScreenPart>,
    /// The dialogue box. In an upright window it is always at the foot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dialogue: Option<ScreenPart>,
    /// The name of who speaks, on the upper edge of the dialogue box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nameplate: Option<ScreenPart>,
    /// The options of a menu in the story, in the room the dialogue box leaves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<ScreenPart>,
    /// The list of pages beside the saves, the settings and the others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub menu: Option<ScreenPart>,
}

/// Where a part is, and how wide.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ScreenPart {
    /// The edge, the corner or the middle of the screen it keeps to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<Anchor>,
    /// How far it is from the edges it keeps to, or to the right of and below
    /// the middle, in points.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f64; 2]>,
    /// How wide it is, in points. It is narrower where there is no room.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
}

/// A place on a screen that a part keeps to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[allow(missing_docs)]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl ScreenLayout {
    /// What is wrong with it: the key it is at, and how.
    pub(crate) fn wrong(&self) -> Vec<(&'static str, String)> {
        use Anchor::{Left, Right, Top, TopLeft, TopRight};
        let mut wrong = Vec::new();
        for (key, part) in [
            ("title", &self.title),
            ("title_menu", &self.title_menu),
            ("dialogue", &self.dialogue),
            ("nameplate", &self.nameplate),
            ("choices", &self.choices),
            ("menu", &self.menu),
        ] {
            let Some(part) = part else { continue };
            let width = part.width;
            if width.is_some_and(|width| !(80.0..=2400.0).contains(&width)) {
                wrong.push((key, format!("the width of `{key}` is between 80 and 2400")));
            }
            let far = |by: &f64| !(-1280.0..=1280.0).contains(by);
            if part.offset.is_some_and(|offset| offset.iter().any(far)) {
                wrong.push((key, format!("the offset of `{key}` is at most 1280")));
            }
            let places: &[Anchor] = match key {
                "nameplate" => &[TopLeft, Top, TopRight],
                "menu" => &[Left, Right, Top],
                _ => continue,
            };
            if part.anchor.is_some_and(|anchor| !places.contains(&anchor)) {
                let named = places.iter().filter_map(|place| {
                    let name = serde_json::to_value(place).ok()?;
                    Some(format!("`{}`", name.as_str()?))
                });
                let named = named.collect::<Vec<_>>().join(", ");
                wrong.push((key, format!("the anchor of `{key}` is one of {named}")));
            }
            if key == "menu" && part.offset.is_some() {
                let message = "the `menu` reaches the edge it is at: it has no `offset`";
                wrong.push((key, message.to_owned()));
            }
            if key == "nameplate" && part.width.is_some() {
                let message = "the `nameplate` is as wide as the name: it has no `width`";
                wrong.push((key, message.to_owned()));
            }
        }
        wrong
    }
}
