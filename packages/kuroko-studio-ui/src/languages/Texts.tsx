import { cleanup, effect, type JSX, keymap, signal, Text, untracked, View } from "nsh";
import type { DataTableColumn, DataTableRef } from "nsh/base";
import { follow } from "kuroko-player-ui";

import { pickExchanged, pickPlace } from "../files";
import type { GameLanguage, Taken, TextRow } from "../native/types";
import type { Studio } from "../studio";
import { Button, Empty, focusNext, Icon, IconButton, Menu, say, Table, Tabs, TextInput } from "../ui";
import { t, tn, w } from "../words";
import { offer } from "./tongues";
import { Unnamed } from "./Unnamed";

type Filter = "all" | "todo" | "changed" | "wrong";

const flat = (text: string) => text.replaceAll("\n", " ");

/** What a text is, where nobody says it. */
const KINDS: Record<TextRow["kind"], string> = {
  line: w("Narrator"),
  option: w("Choice"),
  name: w("Name"),
  title: w("Title"),
  hud: w("On screen"),
  hint: w("Why not"),
  glossary: w("Glossary"),
  menu: w("Menu"),
};

const who = (row: TextRow) => row.speaker ?? t(KINDS[row.kind]);

/** A translation as a table, and one text of it to be written below. */
export function Texts(props: { studio: Studio; language: GameLanguage }): JSX.Element {
  const { studio } = props;
  const { tag, name } = untracked(() => props.language);
  const rows = () => studio.ask<TextRow[]>((project) => project.texts(tag));
  const filter = signal<Filter>("all");
  const query = signal("");
  /** What stays in the list although it no longer belongs there: what was just written. */
  const kept = signal<string | null>(null);
  const fits = (row: TextRow) => {
    const now = filter();
    return now === "all" || (now === "todo" ? row.state === "missing" : now === "changed" ? row.state === "outdated" : (row.problems ?? []).length > 0);
  };
  const shown = () => {
    const wanted = query().trim().toLowerCase();
    const matches = ({ source, text, speaker = "", key }: TextRow) =>
      wanted === "" || [source, text, speaker, key].some((words) => words.toLowerCase().includes(wanted));
    return rows().filter((row) => (fits(row) || row.key === kept()) && matches(row));
  };
  const chosen = signal<string | null>(null);
  const at = () => {
    const index = shown().findIndex(({ key }) => key === chosen());
    return index < 0 ? null : index;
  };
  const row = () => (at() === null ? null : shown()[at()!]!);
  let table: DataTableRef | undefined;
  const choose = (index: number) => {
    const next = shown()[index];
    if (next === undefined) return;
    kept.set(next.key);
    chosen.set(next.key);
    // The stage shows where it is said.
    if (next.file !== undefined && next.line !== undefined) {
      const place = { line: next.line - 1, column: 0 };
      studio.follow(next.file, place);
      studio.look(next.file, place);
    }
  };
  const step = (by: number) => {
    const next = Math.max(0, Math.min(shown().length - 1, (at() ?? -1) + by));
    focusNext();
    choose(next);
    table?.select({ row: next });
  };
  follow(filter, () => kept.set(null));
  effect(() => {
    if (studio.view() !== "write" || studio.section() !== "languages" || row() === null) return;
    cleanup(keymap.bind({ "mod+enter": () => step(1), "mod+shift+enter": () => step(-1) }, { scope: "window", when: "always" }));
  });
  const count = (which: Filter) => rows().filter((row) => (which === "todo" ? row.state === "missing" : which === "changed" ? row.state === "outdated" : (row.problems ?? []).length > 0)).length;
  const numbered = (label: string, number: number) => (number === 0 ? label : `${label} ${number}`);
  const columns = (): DataTableColumn[] => [
    { key: "who", title: t("Who"), width: 112, resizable: true },
    { key: "source", title: t("Script"), width: 160, grow: 1, resizable: true },
    { key: "text", title: name, width: 160, grow: 1, resizable: true },
    {
      key: "state",
      title: "",
      width: 44,
      align: "center",
      renderCell: (cell) => <State row={shown()[cell.row]} />,
    },
  ];
  const cells = () => shown().map((row) => ({ who: who(row), source: flat(row.source), text: flat(row.text), state: "" }));
  return (
    <View class="flex-1">
      <View class="min-h-12 flex-row items-start gap-2 border-b border-border px-3 py-1.5">
        <View class="flex-1 flex-row flex-wrap items-center gap-2">
          <Tabs
            label={t("Which texts")}
            value={filter()}
            onChange={filter.set}
            items={[
              { value: "all", label: t("All") },
              { value: "todo", label: numbered(t("To translate"), count("todo")) },
              { value: "changed", label: numbered(t("Changed"), count("changed")) },
              { value: "wrong", label: numbered(t("To look at"), count("wrong")) },
            ]}
          />
          <TextInput label={t("Find a text")} icon="search" placeholder={t("Find")} value={query()} onInput={query.set} class="min-w-32 flex-1" />
        </View>
        <Exchange studio={studio} language={props.language} />
      </View>
      <Unnamed studio={studio} what={t("Translations hold on to the ids of lines.")} />
      <If
        when={shown().length > 0}
        else={
          <Empty
            icon="check"
            title={filter() === "all" ? t("Nothing is called that") : t("Nothing is left here")}
            hint={filter() === "all" ? t("Another word may find it.") : t("Every text of the game is as it should be.")}
          />
        }
      >
        <Table
          label={t("Texts in %{name}", { name })}
          ref={(ref) => {
            table = ref;
          }}
          columns={columns()}
          rows={cells()}
          selected={at()}
          onSelect={choose}
          onOpen={(index) => {
            focusNext();
            chosen.set(null);
            choose(index);
          }}
        />
      </If>
      <Each of={row() === null ? [] : [chosen()!]} key={(key) => key}>
        {(key) => (
          <If when={row()?.key === key() ? row() : null}>
            {(now) => <Editor studio={studio} tag={tag} name={name} row={now()} onStep={step} />}
          </If>
        )}
      </Each>
    </View>
  );
}

/** Whether something is still to be done about a text. */
function State(props: { row: TextRow | undefined }): JSX.Element {
  const wrong = () => (props.row?.problems ?? []).length > 0;
  return (
    <If when={props.row}>
      {(row) => (
        <View
          accessibilityLabel={wrong() ? t("To look at") : row().state === "missing" ? t("To translate") : row().state === "outdated" ? t("The script has changed") : t("Done")}
          class="items-center"
        >
          <If when={wrong() || row().state === "outdated"} else={<Icon name={row().state === "done" ? "check" : "minus"} size="sm" class={row().state === "done" ? "tint-success" : "tint-faint"} />}>
            <Icon name="warning" size="sm" class="tint-warning" />
          </If>
        </View>
      )}
    </If>
  );
}

interface EditorProps {
  studio: Studio;
  tag: string;
  name: string;
  row: TextRow;
  onStep: (by: number) => void;
}

/** One text and its translation. What is typed is kept when the field is left. */
function Editor(props: EditorProps): JSX.Element {
  const { studio } = props;
  // The field may be left because another text is there.
  const { tag, name, key } = untracked(() => ({ tag: props.tag, name: props.name, key: props.row.key }));
  const place = () => (props.row.file === undefined ? "" : `${props.row.file}:${props.row.line}`);
  return (
    <View role="group" accessibilityLabel={t("Translate")} class="gap-2.5 border-t border-border bg-card px-4 pt-2.5 pb-3.5">
      <View class="h-8 flex-row items-center gap-2">
        <Text class="text-body font-semibold text-foreground">{who(props.row)}</Text>
        <Text class="flex-1 truncate text-note text-faint">{place()}</Text>
        <If when={props.row.file}>
          {(file) => (
            <Button size="sm" variant="ghost" icon="scene" onPress={() => studio.go(file(), { line: (props.row.line ?? 1) - 1, column: 0 })}>
              {t("Open the script")}
            </Button>
          )}
        </If>
        <IconButton icon="previous" size="sm" label={t("The text before")} keys="mod+shift+enter" placement="top" onPress={() => props.onStep(-1)} />
        <IconButton icon="next" size="sm" label={t("The next text")} keys="mod+enter" placement="top" onPress={() => props.onStep(1)} />
      </View>
      <Text class="text-lead text-pretty text-foreground">{props.row.source || props.row.key}</Text>
      <If when={props.row.was}>
        {(was) => (
          <View class="flex-row items-center gap-2.5 rounded-(--radius-control) bg-muted px-2.5 py-2">
            <Icon name="warning" size="sm" class="tint-warning" />
            <Text class="flex-1 text-note text-pretty text-muted-foreground">{t("The script said before: %{was}", { was: was() })}</Text>
            <Button size="sm" onPress={() => studio.confirmText(tag, key)}>{t("It is still right")}</Button>
          </View>
        )}
      </If>
      <TextInput
        label={t("In %{name}", { name })}
        rows={2}
        value={props.row.text}
        placeholder={t("In %{name}", { name })}
        onChange={(text) => studio.translate(tag, key, text)}
      />
      <Each of={props.row.problems ?? []} key={(problem) => problem}>
        {(problem) => (
          <View class="flex-row items-center gap-2">
            <Icon name="warning" size="sm" class="tint-warning" />
            <Text class="flex-1 text-note text-foreground">{said(problem())}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}

/** What the checks say about a translation, in the language of Studio where it is one of the usual things. */
function said(problem: string): string {
  const lost = /^leaves out `(.+)`$/.exec(problem)?.[1];
  if (lost !== undefined) return t("It leaves out %{what}", { what: lost });
  const unknown = /^undeclared variable `(.+)`$/.exec(problem)?.[1];
  return unknown === undefined ? problem : t("The game has no variable %{what}", { what: unknown });
}

/** Giving the texts to others, and taking them back. */
function Exchange(props: { studio: Studio; language: GameLanguage }): JSX.Element {
  const { studio } = props;
  const { tag, name } = untracked(() => props.language);
  const write = async (format: "csv" | "po") => {
    const to = await pickPlace(t("Where to write the texts"), `${tag}.${format}`);
    if (to === null) return;
    const done = studio.takeIn<null | undefined>(t("The texts were not written"), (project) => project.exportTexts(tag, to));
    if (done !== null) say({ kind: "done", title: t("The texts are written"), detail: to });
  };
  const read = async () => {
    const from = await pickExchanged();
    if (from !== null) takeTexts(studio, tag, from);
  };
  return (
    <Menu
      align="end"
      commands={[
        { label: t("Write a table for a spreadsheet…"), icon: "export", run: () => void write("csv") },
        { label: t("Write a PO file for translators…"), icon: "export", run: () => void write("po") },
        { label: t("Take in what came back…"), icon: "enter", run: () => void read() },
        null,
        { label: t("Players can choose %{name}", { name }), checked: props.language.offered, run: () => offer(studio, tag, !props.language.offered) },
      ]}
      trigger={
        <View accessibilityLabel={t("What to do with these texts")} class="size-8 items-center justify-center rounded-(--radius-control) transition-colors duration-120 hover:bg-hover active:bg-press">
          <Icon name="more" />
        </View>
      }
    />
  );
}

/** Takes in a table or a PO file, and says what it was worth. */
export function takeTexts(studio: Studio, tag: string, from: string): void {
  const taken = studio.takeIn<Taken>(t("The translation was not taken in"), (project) => project.importTexts(tag, from));
  if (taken === null) return;
  const { changed, problems = [], outdated = [], unknown = [] } = taken;
  const details = [
    problems.length > 0 && tn(problems.length, "One text leaves something out or is written wrong.", "%{count} texts leave something out or are written wrong."),
    outdated.length > 0 && tn(outdated.length, "One was made from words the script no longer has.", "%{count} were made from words the script no longer has."),
    unknown.length > 0 && tn(unknown.length, "One belongs to no text of the game.", "%{count} belong to no text of the game."),
  ].filter(Boolean);
  say({
    kind: "done",
    title: changed === 0 ? t("Nothing new was in it") : tn(changed, "One translation is new", "%{count} translations are new"),
    detail: details.length > 0 ? details.join(" ") : undefined,
  });
}
