# Working on Kuroko

Kuroko is a cross-platform visual novel engine and visual authoring studio built on Native Shell (NSH), with an open Agent-Native Control Plane (CLI, MCP, Skills).

## Source-of-Truth Planning Docs

Before implementing or refactoring any milestone, read the local planning documents (gitignored under `docs/`):
- `docs/architecture.md` — System architecture blueprint, boundaries, contracts, and NSH integration design.
- `docs/implementation-plan.md` — Phased implementation plan (M1–M4), exact schemas, module specs, and acceptance gates.

**Never** force-add or commit `docs/` to git (`git add -f docs/` is forbidden).
**Do not** create or provide a `README.md` for now; public README documentation is intentionally deferred until requested.

## Native Shell Reference

When implementing NSH integrations (`nshm` crates, `nsh.json`, `nsh-core`, `nsh-base`, `nsh-gpu`, shaders, packaging), consult the local read-only Native Shell checkout at `D:\CodeSpace\Clone\nsh` (for example `examples/rust-exports/`, `docs/dev/components.md`, `docs/dev/rust-classes.md`, `docs/dev/shaders.md`, `docs/dev/dock.md`, `docs/dev/rich-editor.md`, `docs/dev/editor.md`, `docs/dev/embedding.md`, `docs/dev/gpu-views.md`).

**Strictly read-only**: Never modify, format, build, or run tests inside `D:\CodeSpace\Clone\nsh`.

## Architectural Invariants (Must Not Violate)

1. **Zero-UI Pure Rust Core**: `kuroko-script`, `kuroko-project`, and `kuroko-vm` must have zero UI, windowing, or OS-specific dependencies so they compile identically for native desktops, mobile, CLI, MCP, and `wasm32`.
2. **Deterministic Snapshotable VM**: All gameplay progression, rollback, save/load, Studio cursor-as-preview, and headless `kuroko playtest` must go through one deterministic VM reducer. Keep `StoryVars` + `StageState` (rollbackable) strictly separated from `PersistentStore` (never rolls back).
3. **No Embedded General-Purpose Scripting in `.scene.md`**: Script expressions stay strictly within the safe expression subset. Complex UI/minigames cross the `@call` Suspend/Resume pure JSON contract (with mockable schemas) or read-only Persistent HUD bindings.
4. **UI Layer vs Stage Layer Split**: Game UI always renders with NSH native views + TSX + Tailwind. Stage rendering consumes `StageSnapshot` data so Phase 1 (Native Views + WGSL) and Phase 2 (`nsh-gpu` / `wgpu`) remain swappable without changing VM or script semantics.
5. **4-Bus Audio Abstraction**: `kuroko-audio` owns BGM (intro+loop, crossfade), BGS, SE, and Voice (per-character volume, ducking, finish events) with `kira` on native and Web Audio API on Web.
6. **External-Agent-First Studio (No In-Studio LLM in V1)**: Do not build in-studio LLM chat, API key management, or AI patch-approval flows in V1. Expose clean disk-first formats, `kuroko` CLI (`--json`), `kuroko-mcp`, and `skills/kuroko` instead.
7. **Dual-Mode Studio Preview**: Keep the docked Rehearsal Stage inside Studio's native view tree (zero Win32 airspace issues, supports direct manipulation gizmos) and run custom TSX / full-game playtesting in an isolated runner (`AppView` / separate window + `HostChannel`).
8. **Placeholder-First Asset Pipeline**: Unresolved backgrounds, sprites, BGM, or voice references must never crash playback; render clean semantic storyboard placeholders and surface them as diagnostics/unresolved asset entries.

## Code Style & Verification

- Rust edition `2024`, MSRV `1.97` (matching NSH `0.11.0`), license `Apache-2.0` (`Copyright 2026 Kuroko Contributors`).
- Use clear English comments, docstrings on public APIs, and typed errors (`thiserror` in libraries, `anyhow` in CLI/binaries).
- Keep all CLI commands deterministic with `--json` machine-readable output and explicit exit codes.
- Before marking any milestone task ready for review, run the applicable checks:
  - `cargo fmt --all -- --check`
  - `cargo clippy --workspace --all-targets`
  - `cargo test --workspace`
  - `wasm32` check on core crates (`cargo check -p kuroko-script -p kuroko-project -p kuroko-vm --target wasm32-unknown-unknown` when target is installed)
  - `nsh check` / `nsh test` for NSH TSX packages once wired up.
