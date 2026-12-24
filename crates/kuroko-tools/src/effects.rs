//! Checks the programs a game brings to its stage itself:
//! `assets/effects/*.wgsl` and `assets/transitions/*.wgsl`.

use kuroko_project::{AssetKind, CheckReport, EFFECT_UNIFORMS, LoadedProject, Project};
use kuroko_script::{
    Code, Diagnostic, LineIndex, Span,
    ast::{EFFECTS, TRANSITIONS},
};
use nsh_core::shader::{Shader, ShaderError, ShaderInput};

/// What one of them is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    Effect,
    Transition,
}

impl Use {
    fn name(self) -> &'static str {
        match self {
            Use::Effect => "effect",
            Use::Transition => "transition",
        }
    }

    fn kind(self) -> AssetKind {
        match self {
            Use::Effect => AssetKind::Effect,
            Use::Transition => AssetKind::Transition,
        }
    }

    fn help(self) -> &'static str {
        match self {
            Use::Effect => {
                "an effect defines `fn shade(uv: vec2f) -> vec4f`; it reads the stage with \
                `sample_content(uv)`, and `uniforms.amount` says how strong it is"
            }
            Use::Transition => {
                "a transition defines `fn shade(uv: vec2f) -> vec4f`; it reads the pictures with \
                `sample_from(uv)` and `sample_to(uv)`, and `nsh.progress` goes from 0 to 1"
            }
        }
    }

    /// What stands before the first line of its file.
    fn uniforms(self) -> &'static str {
        match self {
            Use::Effect => EFFECT_UNIFORMS,
            Use::Transition => "",
        }
    }

    fn reads(self, input: ShaderInput) -> bool {
        match self {
            Use::Effect => input == ShaderInput::Content,
            Use::Transition => matches!(input, ShaderInput::From | ShaderInput::To),
        }
    }

    /// Those every game has.
    fn known(self) -> &'static [&'static str] {
        match self {
            Use::Effect => &EFFECTS,
            Use::Transition => &TRANSITIONS,
        }
    }

    /// Compiles one for the graphics card and for the web.
    fn compile(self, source: &str) -> Result<(), ShaderError> {
        let shader = Shader::compile(&format!("{}{source}", self.uniforms()))?;
        let mut inputs = shader.inputs().iter();
        if let Some(other) = inputs.find(|input| !self.reads(*input)) {
            let mut error = ShaderError::default();
            let (function, name) = (other.function(), self.name());
            error.message = format!("`{function}` has nothing to read in an {name}");
            if self == Use::Transition {
                error.message = format!("`{function}` has nothing to read in a {name}");
            }
            return Err(error);
        }
        shader.glsl_es().map(|_| ())
    }
}

/// Everything wrong with a game, what its programs say included. The core
/// checks the rest without knowing how anything is drawn.
pub fn check(loaded: &LoadedProject) -> CheckReport {
    let mut report = kuroko_project::check(loaded);
    report.diagnostics.extend(problems(&loaded.project));
    report
}

fn problems(project: &Project) -> Vec<Diagnostic> {
    let mut problems = Vec::new();
    let transitions = project.transitions().iter();
    let transitions = transitions.map(|(name, source)| (name.as_str(), source.as_str()));
    let programs = project.effects().map(|program| (Use::Effect, program));
    let programs = programs.chain(transitions.map(|program| (Use::Transition, program)));
    for (of, (name, source)) in programs {
        let file = Project::expected_path(of.kind(), name);
        let mut report = |span: Span, message: String| {
            let index = LineIndex::new(source);
            let problem = Diagnostic::new(Code::Syntax, &file, source, &index, span, message);
            problems.push(problem.with_help(of.help()));
        };
        if of.known().contains(&name) {
            let what = match of {
                Use::Effect => "an effect",
                Use::Transition => "a transition",
            };
            let message = format!("every game has {what} `{name}`; give this one another name");
            report(Span::new(0, 0), message);
        }
        if let Err(error) = of.compile(source) {
            report(place(source, &error, of.uniforms().len()), error.message);
        }
    }
    problems
}

/// Where in `source` the error is, `uniforms` being how much stands before it.
fn place(source: &str, error: &ShaderError, uniforms: usize) -> Span {
    let Some(before) = error.line.checked_sub(1) else {
        return Span::new(0, 0);
    };
    let mut lines = source.split_inclusive('\n');
    let start: usize = lines.by_ref().take(before as usize).map(str::len).sum();
    let line = lines.next().unwrap_or_default().trim_end();
    let ahead = if before == 0 { uniforms } else { 0 };
    let column = (error.column as usize).saturating_sub(1 + ahead);
    let column = line.floor_char_boundary(column.min(line.len()));
    Span::new(start + column, start + line.len())
}

#[cfg(test)]
mod tests {
    use kuroko_project::MemorySource;

    use super::*;

    const RIPPLE: &str = "// A stone in a pond.\nfn shade(uv: vec2f) -> vec4f {\n  \
        let away = distance(uv, vec2f(0.5));\n  \
        let wave = sin(away * 60.0 - nsh.time * 6.0) * 0.01 * uniforms.amount;\n  \
        return sample_content(uv + (uv - 0.5) * wave);\n}\n";

    fn found(name: &str, source: &str) -> Vec<String> {
        found_in("effects", name, source)
    }

    fn found_in(folder: &str, name: &str, source: &str) -> Vec<String> {
        let game = MemorySource::new()
            .with(
                "kuroko.json",
                r#"{ "schema_version": 1, "id": "com.example.test", "title": "Test",
                    "version": "0.1.0", "entry_scene": "main" }"#,
            )
            .with("scenes/main.scene.md", "## start\n@ending done\n")
            .with(format!("assets/{folder}/{name}.wgsl"), source);
        let report = check(&Project::load(&game).unwrap());
        report.diagnostics.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn an_effect_is_compiled() {
        assert_eq!(found("ripple", RIPPLE), [""; 0]);
    }

    #[test]
    fn a_broken_effect_is_told_with_its_place() {
        for (source, place, what) in [
            (RIPPLE.replace("away * 60.0", "far * 60.0"), "4:18", "far"),
            (
                "fn shade(uv: vec2f) -> vec4f { return nothing; }".to_owned(),
                "1:39",
                "nothing",
            ),
            ("fn other() {}".to_owned(), "1:1", "shade"),
            (
                "fn shade(uv: vec2f) -> vec4f { return sample_from(uv); }".to_owned(),
                "1:1",
                "`sample_from` has nothing to read",
            ),
        ] {
            let found = found("ripple", &source);
            let [problem] = &found[..] else {
                panic!("{source}: {found:#?}")
            };
            let at = format!("assets/effects/ripple.wgsl:{place}");
            assert!(
                problem.contains("KRK-E001") && problem.contains(&at) && problem.contains(what),
                "{problem}"
            );
        }
    }

    #[test]
    fn the_effects_of_kuroko_keep_their_names() {
        let found = found("rain", RIPPLE);
        assert!(
            found[0].contains("every game has an effect `rain`"),
            "{found:?}"
        );
    }

    #[test]
    fn a_transition_is_compiled() {
        let curtain = "fn shade(uv: vec2f) -> vec4f {\n  \
            return mix(sample_from(uv), sample_to(uv), step(uv.x, nsh.progress));\n}\n";
        assert_eq!(found_in("transitions", "curtain", curtain), [""; 0]);
        let broken = curtain.replace("nsh.progress", "progress");
        let found = found_in("transitions", "curtain", &broken);
        let [problem] = &found[..] else {
            panic!("{found:#?}")
        };
        assert!(
            problem.contains("assets/transitions/curtain.wgsl:2:"),
            "{problem}"
        );
        let reads = curtain.replace("sample_from", "sample_content");
        let found = found_in("transitions", "curtain", &reads);
        assert!(found[0].contains("`sample_content` has nothing to read in a transition"));
        let found = found_in("transitions", "blinds", curtain);
        assert!(found[0].contains("every game has a transition `blinds`"));
    }
}
