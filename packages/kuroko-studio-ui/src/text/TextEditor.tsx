import { cleanup, effect, type JSX, signal, untracked } from "nsh";
import { Editor, type EditorCompletionRequest, type EditorDecoration, type EditorRef } from "nsh/base";

import type { Buffer } from "../buffer";
import { mergeScene } from "../native/script";
import type { CompletionItem, DocNode, Position } from "../native/types";
import type { Mark } from "../places";
import type { Studio } from "../studio";

export interface TextEditorProps {
  studio: Studio;
  buffer: Buffer;
  label: string;
  language: "scene" | "markdown" | "yaml" | "json";
  /** Numbers the lines, as for scripts. */
  code?: boolean;
  /** Whether it is the one in view, which goes where the writer is sent. */
  shown?: () => boolean;
  onCaret?: (at: Position) => void;
  /** Where the writer is in the file: the caret goes there when the text comes into view. Without it, where they were in it last. */
  caret?: () => Position | null;
  /** The line that has the mark in the margin; `null` for none. The margin has room for it as soon as it may have one. */
  marked?: () => number | null;
  /** Where something of its own would go that belongs to what the caret is in: the end of that. */
  after?: () => Position;
  /** What can be written at a place. */
  complete?: (text: string, at: Position) => CompletionItem[];
  /** The characters that ask for it. */
  triggers?: string;
}

/** A file as text, with its problems underlined. It is saved once the focus leaves it. */
export function TextEditor(props: TextEditorProps): JSX.Element {
  const { studio, buffer } = props;
  let editor!: EditorRef;
  const problems = () =>
    studio
      .snapshot()
      .problems.filter((problem) => problem.file === buffer.file)
      .map(({ range, severity, message, help, code }) => ({
        range,
        severity,
        code,
        message: help === null ? message : `${message}\n${help}`,
      }));

  // Only what others wrote is given to the editor. NSH 0.10.1 takes the first text that it reported and gets back for
  // a new one when another key was pressed meanwhile, and the caret ends up before that key.
  const given = signal(untracked(buffer.text));
  const unwatch = buffer.watch(() => {
    if (buffer.origin === "source") return;
    const text = untracked(buffer.text);
    // What it was given last, and what was written here since is to go: the signal would not change.
    if (text === untracked(given)) editor.setValue(text);
    else given.set(text);
  });
  cleanup(unwatch);

  const mark = (line: number, look: string): EditorDecoration => {
    const at = { line, column: 0 };
    return { range: { start: at, end: at }, gutter: { class: look } };
  };
  /** The one that is not seen keeps the room, so that no line moves as the other comes and goes. */
  const marks = (): EditorDecoration[] => {
    const line = props.marked?.();
    if (line === undefined) return [];
    return line === null ? [mark(0, "bg-transparent")] : [mark(line, "rounded-full bg-muted-foreground")];
  };

  let visited = 0;
  effect(() => {
    const visit = studio.visit();
    if (visit === null || visit.id === visited || visit.file !== buffer.file || !(props.shown?.() ?? true)) return;
    visited = visit.id;
    // Once the editor is laid out.
    requestAnimationFrame(() => {
      select(visit.at, visit.mark);
      if (visit.focus) editor.focus();
    });
  });

  let [caret, anchor]: [Position | null, Position | null] = [null, null];
  /** Puts the caret at a place, exactly where somebody was, if they say so. */
  const select = (at: Position, mark: Mark | null) => {
    const exact = mark?.mode === "source";
    const head = exact ? { line: at.line, column: mark.head } : at;
    editor.setSelections([{ anchor: exact ? { line: at.line + mark.lines, column: mark.anchor } : head, head }]);
    editor.revealPosition(head, true);
  };
  effect(() => {
    if (!(props.shown?.() ?? true)) return;
    const last = untracked(() => studio.caretIn(buffer.file));
    const at = props.caret === undefined ? (last?.at ?? null) : untracked(props.caret);
    if (at === null || at.line === caret?.line) return;
    // Once the editor is laid out.
    requestAnimationFrame(() => select(at, at.line === last?.at.line ? last.mark : null));
  });

  // A page beside the script keeps its keys to itself.
  effect(() => {
    if (!(props.shown?.() ?? true)) return;
    const type = (tag: string) => {
      editor.insert(tag);
      return true;
    };
    const where = () => {
      const [at, end] = [caret, anchor ?? caret];
      return at && end && { at, mark: { mode: "source" as const, head: at.column, anchor: end.column, lines: end.line - at.line, top: null } };
    };
    const { after } = props;
    const put = (blocks: readonly DocNode[]) => {
      const end = after!();
      const written = mergeScene("", { type: "doc", content: [...blocks] }).text.trim();
      const next = untracked(buffer.text).split("\n")[end.line + 1];
      editor.edit([{ range: { start: end, end }, text: `\n\n${written}${next === undefined || next.trim() === "" ? "" : "\n"}` }]);
      const start = { line: end.line + 2, column: 0 };
      editor.setSelections([{ anchor: start, head: start }]);
      editor.revealPosition(start, true);
      editor.focus();
    };
    const retrace = (again: boolean) => editor.run(again ? "redo" : "undo");
    cleanup(studio.inView({ file: buffer.file, caret: where, retrace, type: props.code ? type : undefined, put: after ? put : undefined }));
  });

  const complete = ({ id, position }: EditorCompletionRequest) => {
    const items = props.complete?.(untracked(buffer.text), position) ?? [];
    editor.presentCompletions(id, items as Parameters<EditorRef["presentCompletions"]>[1]);
  };

  return (
    <Editor
      ref={(ref) => {
        editor = ref;
      }}
      accessibilityLabel={props.label}
      value={given()}
      language={props.language}
      softWrap
      lineNumbers={props.code ?? false}
      folding={false}
      indentGuides={false}
      activeLine={props.code ?? false}
      fontSize={15}
      lineHeight={25}
      scrollBeyondLastLine={4}
      diagnostics={problems()}
      decorations={marks()}
      gutterDecorationsWidth={5}
      completion={props.complete !== undefined}
      completionTriggerCharacters={[...(props.triggers ?? "")]}
      onCompletionRequest={complete}
      onChange={({ value }) => studio.write(buffer.file, value, "source")}
      onSelectionChange={({ selections }) => {
        if (selections[0] === undefined) return;
        ({ head: caret, anchor } = selections[0]);
        props.onCaret?.(selections[0].head);
      }}
      onBlur={() => studio.save(buffer.file)}
      class="flex-1"
      classes={{
        content: props.code ? "pr-6" : "px-8 py-6",
        activeLine: "bg-hover",
        selection: "bg-accent/20",
        completionMenu: "rounded-(--radius-popup) border border-border bg-popover p-1 shadow-lg",
        completionItem: "rounded-(--radius-control) text-body",
        selectedCompletionItem: "bg-chosen text-popover-foreground",
        completionMatch: "font-semibold text-accent",
        completionDocumentation: "rounded-(--radius-popup) border border-border bg-popover p-2 shadow-lg",
        diagnosticWarning: "border-warning",
      }}
    />
  );
}
