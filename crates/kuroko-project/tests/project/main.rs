//! Tests of the project model, over in-memory projects.
#![allow(missing_docs)]

mod anchors;
mod assets;
mod checks;
mod collections;
mod components;
mod files;
mod graph;
mod menu;
mod stories;
mod translations;

use kuroko_project::{CheckReport, LoadedProject, MemorySource, Project, check};
use kuroko_script::Diagnostic;

pub(crate) const MANIFEST: &str = r#"{
  "schema_version": 1,
  "id": "com.example.test",
  "title": "Test",
  "version": "0.1.0",
  "entry_scene": "main",
  "variables": {
    "player.name": { "type": "string", "default": "Yuma" },
    "affection.rin": { "type": "int", "default": 0 },
    "mood": { "type": "float", "default": 1 },
    "met": { "type": "bool", "default": false },
    "items": { "type": "list", "default": [] }
  },
  "persistent_variables": { "cleared": { "type": "bool", "default": false } }
}"#;

pub(crate) const RIN: &str = "id: rin\nname: Rin\naliases: [\"Rin-chan\", \"凛\"]\nexpressions:\n  normal: \"assets/chars/rin_normal.png\"\n";

const EXTENSIONS: &str = r#"{
  "calls": {
    "ui:NameInput": {
      "kind": "ui",
      "module": "./NameInput.tsx",
      "args_schema": {
        "default": { "type": "string", "optional": true },
        "max": { "type": "int" }
      },
      "returns_schema": { "type": "string" },
      "mock_return": "Yuma"
    },
    "logic:log": { "kind": "logic", "module": "./logic.ts" }
  }
}"#;

/// A project without findings but for what `scene` causes.
pub(crate) fn source(scene: &str) -> MemorySource {
    MemorySource::new()
        .with("kuroko.json", MANIFEST)
        .with("characters/rin.yaml", RIN)
        .with("ui/extensions.json", EXTENSIONS)
        .with("scenes/main.scene.md", scene)
        .with_asset("ui/NameInput.tsx")
        .with_asset("ui/logic.ts")
        .with_asset("assets/chars/rin_normal.png")
        .with_asset("assets/bg/roof.webp")
}

pub(crate) fn load(source: &MemorySource) -> LoadedProject {
    Project::load(source).expect("the project loads")
}

pub(crate) fn report(source: &MemorySource) -> CheckReport {
    check(&load(source))
}

/// `code line:col message` of every finding.
pub(crate) fn findings(source: &MemorySource) -> Vec<String> {
    report(source).diagnostics.iter().map(line).collect()
}

pub(crate) fn line(d: &Diagnostic) -> String {
    format!("{} {}:{}:{} {}", d.code, d.file, d.line, d.col, d.message)
}

/// The findings of a scene that ends properly after `body`.
pub(crate) fn scene_findings(body: &str) -> Vec<String> {
    findings(&source(&format!(
        "## start\n{body}\n\n@ending done \"Done\"\n"
    )))
}

#[track_caller]
pub(crate) fn assert_only(findings: &[String], expected: &str) {
    assert_eq!(
        findings.len(),
        1,
        "expected only `{expected}`, found {findings:#?}"
    );
    assert!(
        findings[0].starts_with(expected),
        "expected `{expected}`, found `{}`",
        findings[0]
    );
}
