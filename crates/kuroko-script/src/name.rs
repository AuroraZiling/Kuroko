//! Names in staging that have variables in them, such as `rin/{{mood}}` or
//! `street_{{weather}}`. The tree keeps them as they are written.

use std::borrow::Cow;

use crate::scan::is_var_path;

/// A part of a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamePart<'a> {
    /// What is written stands for itself.
    Text(&'a str),
    /// The value of a variable stands here.
    Var(&'a str),
}

/// The parts of `name`.
pub fn name_parts(name: &str) -> Vec<NamePart<'_>> {
    let mut parts = Vec::new();
    let mut rest = name;
    while let Some((before, after)) = rest.split_once("{{") {
        let var = after.split_once("}}");
        let Some((var, after)) = var.filter(|(var, _)| is_var_path(var)) else {
            break;
        };
        if !before.is_empty() {
            parts.push(NamePart::Text(before));
        }
        parts.push(NamePart::Var(var));
        rest = after;
    }
    if !rest.is_empty() {
        parts.push(NamePart::Text(rest));
    }
    parts
}

/// The variables in `name`.
pub fn name_vars(name: &str) -> impl Iterator<Item = &str> {
    name_parts(name).into_iter().filter_map(|part| match part {
        NamePart::Var(var) => Some(var),
        NamePart::Text(_) => None,
    })
}

/// `name` with what `value` gives for each of its variables.
pub fn fill_name(name: &str, mut value: impl FnMut(&str) -> String) -> Cow<'_, str> {
    if !name.contains("{{") {
        return Cow::Borrowed(name);
    }
    let part = |part| match part {
        NamePart::Text(text) => Cow::Borrowed(text),
        NamePart::Var(var) => Cow::Owned(value(var)),
    };
    Cow::Owned(name_parts(name).into_iter().map(part).collect())
}

/// Whether `name` is `text` for some value of its variables.
pub fn name_fits(name: &str, text: &str) -> bool {
    fn fits(parts: &[NamePart<'_>], text: &str) -> bool {
        match parts {
            [] => text.is_empty(),
            [NamePart::Text(written), rest @ ..] => text
                .strip_prefix(written)
                .is_some_and(|after| fits(rest, after)),
            [NamePart::Var(_), rest @ ..] => text
                .char_indices()
                .map(|(at, c)| at + c.len_utf8())
                .any(|end| fits(rest, &text[end..])),
        }
    }
    fits(&name_parts(name), text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_filled_with_values() {
        let value = |var: &str| match var {
            "mood" => "shy".to_owned(),
            "affection.rin" => "3".to_owned(),
            other => format!("<{other}>"),
        };
        assert_eq!(fill_name("smile", value), "smile");
        assert_eq!(fill_name("{{mood}}_{{affection.rin}}x", value), "shy_3x");
        assert_eq!(
            name_vars("a{{mood}}{{affection.rin}}").collect::<Vec<_>>(),
            ["mood", "affection.rin"]
        );
        // What is no variable stays, for the parser to refuse.
        for broken in ["{{", "a{{b", "{{a b}}", "{{}}"] {
            assert_eq!(fill_name(broken, value), broken);
        }
    }

    #[test]
    fn a_name_fits_what_it_can_become() {
        assert!(name_fits("street_{{weather}}", "street_rain"));
        assert!(name_fits("{{place}}_{{time}}", "old_town_night"));
        assert!(name_fits("roof", "roof"));
        assert!(!name_fits("street_{{weather}}", "street_"));
        assert!(!name_fits("street_{{weather}}", "roof_rain"));
        assert!(!name_fits("{{place}}_night", "street_day"));
    }
}
