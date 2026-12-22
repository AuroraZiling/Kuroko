//! Which of a game's languages a player reads.

/// The first of the `wanted` languages that is among the `offered` ones. A
/// language counts in another country's form when the game has none closer.
pub(crate) fn best_match<'a>(wanted: &[String], offered: &[&'a str]) -> Option<&'a str> {
    wanted.iter().find_map(|wanted| {
        let same = |offered: &&&str| offered.eq_ignore_ascii_case(wanted);
        let near = |offered: &&&str| written(offered) == written(wanted);
        let far = |offered: &&&str| written(offered).0 == written(wanted).0;
        let mut found = offered.iter().find(same);
        found = found.or_else(|| offered.iter().find(near));
        found.or_else(|| offered.iter().find(far)).copied()
    })
}

/// A tag's language, and its script where the country decides it.
fn written(tag: &str) -> (String, Option<&'static str>) {
    let tag = tag.to_ascii_lowercase().replace('_', "-");
    let mut parts = tag.split('-');
    let language = parts.next().unwrap_or_default().to_owned();
    let traditional = parts.any(|part| matches!(part, "hant" | "tw" | "hk" | "mo"));
    let script = (language == "zh").then_some(if traditional { "hant" } else { "hans" });
    (language, script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_language_is_found() {
        let game = ["en", "zh-CN", "zh-TW", "pt-BR"];
        for (wanted, found) in [
            (&["zh-CN"][..], Some("zh-CN")),
            (&["zh-Hant-HK"], Some("zh-TW")),
            (&["zh-SG"], Some("zh-CN")),
            (&["pt_PT"], Some("pt-BR")),
            (&["en-GB", "zh-CN"], Some("en")),
            (&["fr-FR", "zh-CN"], Some("zh-CN")),
            (&["fr-FR"], None),
        ] {
            let wanted: Vec<_> = wanted.iter().map(|tag| (*tag).to_owned()).collect();
            assert_eq!(best_match(&wanted, &game), found, "{wanted:?}");
        }
        assert_eq!(
            best_match(&["zh-TW".to_owned()], &["en", "zh-CN"]),
            Some("zh-CN")
        );
    }
}
