//! Checks the screen effects a game brings itself, `assets/effects/*.wgsl`.

use kuroko_project::{AssetKind, CheckReport, EFFECT_UNIFORMS, LoadedProject, Project};
use kuroko_script::{Code, Diagnostic, LineIndex, Span, ast::EFFECTS};
use nsh_core::shader::{Shader, ShaderError, ShaderInput};

const HELP: &str = "an effect defines `fn shade(uv: vec2f) -> vec4f`; it reads the stage with \
    `sample_content(uv)`, and `uniforms.amount` says how strong it is";

/// Everything wrong with a game, what its effects say included. The core
/// checks the rest without knowing how anything is drawn.
pub fn check(loaded: &LoadedProject) -> CheckReport {
    let mut report = kuroko_project::check(loaded);
    report.diagnostics.extend(problems(&loaded.project));
    report
}

fn problems(project: &Project) -> Vec<Diagnostic> {
    let mut problems = Vec::new();
    for (name, source) in project.effects() {
        let file = Project::expected_path(AssetKind::Effect, name);
        let mut report = |span: Span, message: String| {
            let index = LineIndex::new(source);
            let problem = Diagnostic::new(Code::Syntax, &file, source, &index, span, message);
            problems.push(problem.with_help(HELP));
        };
        if EFFECTS.contains(&name) {
            let message = format!("every game has an effect `{name}`; give this one another name");
            report(Span::new(0, 0), message);
        }
        if let Err(error) = compile(source) {
            report(place(source, &error), error.message);
        }
    }
    problems
}

/// Compiles an effect for the graphics card and for the web.
fn compile(source: &str) -> Result<(), ShaderError> {
    let shader = Shader::compile(&format!("{EFFECT_UNIFORMS}{source}"))?;
    let mut inputs = shader.inputs().iter();
    if let Some(other) = inputs.find(|input| *input != ShaderInput::Content) {
        let mut error = ShaderError::default();
        error.message = format!("`{}` has nothing to read in an effect", other.function());
        return Err(error);
    }
    shader.glsl_es().map(|_| ())
}

/// Where in `source` the error is.
fn place(source: &str, error: &ShaderError) -> Span {
    let Some(before) = error.line.checked_sub(1) else {
        return Span::new(0, 0);
    };
    let mut lines = source.split_inclusive('\n');
    let start: usize = lines.by_ref().take(before as usize).map(str::len).sum();
    let line = lines.next().unwrap_or_default().trim_end();
    // The uniforms stand before the first line.
    let ahead = if before == 0 {
        EFFECT_UNIFORMS.len()
    } else {
        0
    };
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
        let game = MemorySource::new()
            .with(
                "kuroko.json",
                r#"{ "schema_version": 1, "id": "com.example.test", "title": "Test",
                    "version": "0.1.0", "entry_scene": "main" }"#,
            )
            .with("scenes/main.scene.md", "## start\n@ending done\n")
            .with(format!("assets/effects/{name}.wgsl"), source);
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
}
