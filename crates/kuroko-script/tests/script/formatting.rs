use kuroko_script::format_scene;

use crate::{parse, valid};

#[test]
fn canonical_form() {
    let source = "\n---\ntitle:   Rooftop\n---\n##   start   |  The Rooftop\n@bg   roof    wait   \"Sunset\"   transition=dissolve( 800ms )\n@bgm sunset volume=0.80\n\n\n\n<!--   wind   -->\n**Rin**(shy ,voice=a):   Hi.\n   Again.\n**Sora**: Yo.\n@if a&&(b||c)\n@set x=(1+2)*3\n@endif\n";
    let expected = "---\ntitle:   Rooftop\n---\n\n## start | The Rooftop\n\n@bg roof \"Sunset\" transition=dissolve(0.8s) wait\n@bgm sunset volume=0.8\n\n<!-- wind -->\n**Rin** (shy, voice=a): Hi.\nAgain.\n\n**Sora**: Yo.\n\n@if a && (b || c)\n  @set x = (1 + 2) * 3\n@endif\n";
    let ast = valid(source);
    assert_eq!(format_scene(&ast), expected);
}

#[test]
fn comments_survive_everywhere() {
    let source = "<!-- top -->\n\n## start\n\n@se bell <!-- loud -->\n<!-- several\nlines -->\n\nText <!-- inline --> here.\n\n@choice <!-- menu -->\n<!-- option -->\n- Go -> @jump #x <!-- done -->\n\n@if a <!-- if -->\n  @hud hide\n@else <!-- else -->\n  @hud show\n@endif <!-- end -->\n\n<!-- bottom -->\n";
    assert_eq!(format_scene(&valid(source)), source);
}

#[test]
fn strings_with_comment_markers_are_not_comments() {
    let source = "@bg roof \"a <!-- b -->\"\n";
    assert_eq!(format_scene(&valid(source)), source);
}

#[test]
fn text_that_looks_like_markup_is_escaped_again() {
    for text in [
        r"\@a",
        r"\# a",
        r"\**a** b",
        r"\- a",
        r"\---",
        r"a \{b} c",
        r"a \<!-- b",
        r"a \\{w}",
    ] {
        let source = format!("{text}\n");
        assert_eq!(format_scene(&valid(&source)), source);
    }
    // Only where it would read as markup.
    let source = "**Rin**: @home # 1 - 2\n";
    assert_eq!(format_scene(&valid(source)), source);
    let source = "@choice\n- a \\-> b \\[if: c -> @jump #x\n";
    assert_eq!(format_scene(&valid(source)), source);
}

/// A small deterministic generator: random documents built from fragments of
/// every construct must round trip, whatever their order and spacing.
#[test]
fn random_documents_round_trip() {
    const FRAGMENTS: [&str; 32] = [
        "## l{n} | T",
        "Narration with {shake}a {color=#fff}b{/color}{/shake}.",
        "Two\nlines {ruby:a|b} {{x.y}}.",
        "**Rin** (shy, voice=v{n}): Hi {w=0.25}there{nw}",
        "**Rin** as \"?\": \\{literal\\} {do: @se a; @show rin/b at=(0.2, 1)}!",
        "@bg k{n} \"d \\\"q\\\"\" transition=blinds(0.35s) wait",
        "@show rin/shy at=center_left z=3 enter=slide_up(0.2s)",
        "@show rin outfit=summer pose=lean",
        "@prop lantern \"A lantern\" at=(0.4, 0.7) size=0.3 enter=pop",
        "@prop all clear exit=fade(0.2s)",
        "**Rin** ({{mood}}): Well{do: @show rin/{{mood}} outfit={{x.y}}; @bg a_{{b}}}, {{x.y}}{w}.",
        "@bg street_{{weather}} transition=dissolve",
        "@move rin at=(0.25, 0.9) duration=0.333s ease=spring",
        "@camera pan=(-0.1, 0) roll=2.5 shake=0.5 reset",
        "@bgm m loop_start=1.234567 volume=0.1",
        "@stop bgs:rain fade=1s",
        "@set a = !(b || c) && -d - (e - f) <= g % (2 * 3)",
        "@set l = [1, 2.0, \"x\\ny\", [true]] + \"z\"",
        "@call ui:Map(a=1, b=\"x, y\", c=[1, 2]) -> place",
        "@wait 1.25s lock",
        "@choice\n- A [if: a] -> @set x += 1; @jump #l0\n- B [disabled_if: !b, hint: \"h\"] ->",
        "@if a\nInside.\n@elif b\n@if c\n@hud hide\n@endif\n@else\n@return\n@endif",
        "<!-- a comment -->",
        "<!-- @id id{n} -->\nFrozen.",
        "@jump s-1#l0 <!-- away -->",
        "@ending e \"E\"",
        "@fx rain intensity=0.4 duration=2s",
        "{b}Bold {i}both{/i}{/b} {font=f}x{/font} {term:t|a word}.",
        "@call s-1#l0(a=1, b=\"x, y\") -> local.place",
        "@local n = max(1, 2) - 1",
        "@random roll = -1..(a + 6) * 2",
        "@choice timeout=1.5s default=2\n- A -> @call #l0; @return a\n- B -> @local b = 1",
    ];
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    let mut random = |bound: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % bound as u64) as usize
    };
    for _ in 0..400 {
        let mut source = String::new();
        for n in 0..random(14) + 1 {
            source.push_str(&FRAGMENTS[random(FRAGMENTS.len())].replace("{n}", &n.to_string()));
            source.push_str(["\n\n", "\n\n\n", "\n  \n"][random(3)]);
        }
        valid(&source);
    }
}

/// Damaged documents never panic, and formatting them is stable.
#[test]
fn truncated_documents_never_panic() {
    let source = "---\nid: a\n---\n## l | T\n<!-- @id x -->\n**凛** as \"?\" (shy, voice=v): 你{do: @se a}好 {ruby:a|b}\n@if a && b\nx\n@else\ny\n@endif\n@choice\n- A [if: c] -> @jump #l\n@bg k \"d\" transition=dissolve(1s)\n";
    for (end, _) in source.char_indices() {
        for start in [0, 14] {
            if start > end {
                continue;
            }
            let formatted = format_scene(&parse(&source[start..end]).ast);
            assert_eq!(
                format_scene(&parse(&formatted).ast),
                formatted,
                "{}",
                &source[start..end]
            );
        }
    }
}
