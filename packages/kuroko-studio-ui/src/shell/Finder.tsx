import { cleanup, effect, type InputRef, type JSX, keymap, signal, Text, untracked, View, type ViewRef } from "nsh";
import { Button as Base, Command, type CommandRef, Dialog, Input } from "nsh/base";
import { follow } from "kuroko-player-ui";

import { commandsFor, commandsForFace, copy, preview } from "../library/commands";
import { HEARD } from "../library/hearing";
import { type FileKind, FILES, type Item, lookOf, spaced } from "../library/items";
import { Picture } from "../library/Lift";
import { Hearable } from "../library/Listen";
import { entryOf } from "../library/shown";
import type { Found } from "../native/types";
import type { Referent } from "../references";
import type { Studio } from "../studio";
import { type Commands, ContextMenu, Icon, IconButton, type IconName, POPUP_ROW } from "../ui";
import { pair } from "../wording";
import { t } from "../words";
import { carryOut, type Window } from "./commands";
import { aboutOf, doesOf, type Finding, itemOf, KINDS, type Row } from "./finding";

/** The kinds of what is shown larger, or heard, before anybody goes there. */
const SEEN: readonly Found["kind"][] = ["asset", "expression", "animation", "character"];

/** Finds anything of the game, and does what can be done from here. */
export function Finder(props: { studio: Studio; finding: Finding; window: Window }): JSX.Element {
  const { studio, finding, window } = props;
  const { open, query, rows, chosen } = finding;
  let field: InputRef | undefined;
  let list: CommandRef | undefined;
  /** The rows that are drawn, for screen readers. */
  const views = new Map<string, ViewRef>();
  const row = (id: string | null) => rows().find((row) => row.id === id) ?? null;
  const first = () => rows().find((row) => !off(row)) ?? null;
  const at = () => row(chosen()) ?? first();
  /** Up and down go around the ends, and past what cannot be done. */
  const move = (by: number) => {
    const all = rows().filter((row) => !off(row));
    if (all.length === 0) return;
    const now = all.findIndex(({ id }) => id === at()?.id);
    const far = Math.abs(by) > 1;
    const next = far ? Math.max(0, Math.min(all.length - 1, now + by)) : (now + by + all.length) % all.length;
    list?.highlight(all[next]!.id);
  };
  const seen = (row: Row | null): Item | null => (row?.is === "found" && SEEN.includes(row.found.kind) ? itemOf(row.found) : null);
  /** Those of the same kind that were found with it, to look through. */
  const among = (item: Item) => () =>
    rows().flatMap((row) => {
      const other = seen(row);
      return other !== null && other.kind === item.kind ? [other] : [];
    });
  const look = (row: Row | null) => {
    const item = seen(row);
    if (item !== null) preview(studio, item, among(item));
  };
  const choose = (row: Row | null) => {
    if (row === null || off(row)) return;
    if (row.is === "way") return finding.look(row.sign);
    if (row.is === "more") return finding.widen(row.group);
    chosen.set(row.id);
    finding.close();
    // The keyboard is back where it was before anything is done there.
    if (row.is === "found") queueMicrotask(() => finding.show(row.found));
    if (row.is === "command") queueMicrotask(() => carryOut(window, row.id));
  };
  // The first of what was found is at the caret, unless the one that was is there still.
  follow(
    () => rows().map(({ id }) => id).join("\n"),
    () => {
      const next = at();
      if (open() && next !== null) list?.highlight(next.id);
    },
  );
  // It opens as it was left: what was looked for is chosen as a whole, so that other words take its place at once.
  follow(open, (now) => {
    if (!now) return studio.listener.stop();
    const last = untracked(chosen);
    queueMicrotask(() => {
      const { length } = query();
      field?.focus();
      if (finding.sign() === "" && length > 0) field?.setSelection(0, length);
      else field?.setSelection(length);
      if (last !== null && row(last) !== null) list?.highlight(last);
    });
  });
  // The field takes these for its own, unless they are the window's.
  const keys = { "alt+enter": () => look(at()), down: () => move(1), up: () => move(-1), pagedown: () => move(8), pageup: () => move(-8) };
  effect(() => {
    if (open() && studio.viewer.item() === null) cleanup(keymap.bind(keys, { scope: "window", when: "always" }));
  });
  return (
    <Dialog
      open={open()}
      animation="fade"
      accessibilityLabel={t("Find anything")}
      onOpenChange={({ open }) => !open && finding.close()}
      backdropClass="bg-veil"
      class="flex-1 items-center pt-24"
      style={{ pointerEvents: "box-none" }}
    >
      <View class="w-160 overflow-hidden rounded-(--radius-popup) border border-border bg-popover shadow-xl">
        <View
          class="h-12 flex-row items-center gap-2.5 border-b border-border pr-2 pl-4"
        >
          <Icon name="search" class="tint-faint" />
          <Input
            ref={(ref) => {
              field = ref;
            }}
            accessibilityLabel={t("Find anything")}
            accessibilityActiveDescendant={views.get(chosen() ?? "") ?? null}
            placeholder={t("A name, words of a line, a command")}
            value={query()}
            autoFocus
            autoCorrect={false}
            onChange={({ value }) => finding.look(value)}
            onSubmit={() => choose(at())}
            class="flex-1 self-stretch bg-transparent text-lead text-foreground placeholder:text-faint outline-none"
          />
          <If when={query() !== ""}>
            <IconButton
              icon="close"
              size="sm"
              label={t("Look for something else")}
              onPress={() => {
                finding.forget();
                field?.focus();
              }}
            />
          </If>
        </View>
        <Command
          ref={(ref) => {
            list = ref;
          }}
          accessibilityLabel={t("What was found")}
          searchable={false}
          filterable={false}
          items={rows().map((row) => ({ id: row.id, label: nameOf(row), group: row.group, disabled: off(row) }))}
          onHighlightChange={({ highlighted }) => highlighted !== null && open() && chosen.set(highlighted)}
          onSelect={({ id }) => choose(row(id))}
          class="outline-none"
          listClass="max-h-100 p-1.5"
          groupClass="px-2 pt-2 pb-1 text-note font-medium text-faint"
          itemClass={`${POPUP_ROW} h-11 disabled:opacity-60`}
          empty={
            <Text class="px-4 py-6 text-center text-body text-muted-foreground">
              {finding.sign() === ">" ? t("No command has these words.") : finding.sign() === "?" ? t("No shortcut has these words.") : t("Nothing has these words.")}
            </Text>
          }
          renderItem={(item) => (
            // A row may be drawn once more after its place in the list is gone.
            <If when={row(item.id)}>
              {(row) => (
                <View
                  ref={(view) => {
                    views.set(item.id, view);
                  }}
                  class="min-w-0 flex-1"
                >
                  <Entry studio={studio} row={row()} chosen={chosen() === item.id} onPreview={() => look(row())} onChoose={() => choose(row())} />
                </View>
              )}
            </If>
          )}
        />
        <If when={at()}>
          {(row) => (
            <View class="h-8 flex-row items-center gap-4 border-t border-border px-4">
              <Does keys="enter" words={doesOf(row())} />
              <If when={seen(row())}>
                {(item) => <Does keys="alt+enter" words={HEARD.includes(item().kind) ? t("Listen") : t("Preview")} onPress={() => look(row())} />}
              </If>
            </View>
          )}
        </If>
      </View>
    </Dialog>
  );
}

const off = (row: Row): boolean => row.is === "keys" || (row.is === "command" && row.found.command.disabled === true);

/** What a row is called. */
function nameOf(row: Row): string {
  if (row.is === "found") {
    const { kind, key, title, excerpt } = row.found;
    if (kind === "asset" || kind === "animation") return spaced(key);
    if (kind === "variable") return key;
    if (kind === "use" || kind === "line" || kind === "text" || kind === "lore" || kind === "glossary") return excerpt || title;
    return title;
  }
  if (row.is === "command") return row.found.name;
  if (row.is === "keys") return row.does;
  return row.is === "way" ? row.name : t("Show all %{count}", { count: row.count });
}

/** What a key does with the row that is chosen. */
function Does(props: { keys: string; words: string; onPress?: () => void }): JSX.Element {
  return (
    <View class="min-w-0 shrink flex-row items-center gap-1.5">
      <Text class="shrink-0 text-note text-faint">{keymap.label(props.keys)}</Text>
      <If when={props.onPress} else={<Text class="min-w-0 shrink truncate text-note text-muted-foreground">{props.words}</Text>}>
        {(press) => (
          <Base onPress={() => press()()} class="rounded-(--radius-control)">
            <Text class="text-note text-muted-foreground hover:text-foreground">{props.words}</Text>
          </Base>
        )}
      </If>
    </View>
  );
}

interface EntryProps {
  studio: Studio;
  row: Row;
  chosen: boolean;
  onPreview: () => void;
  onChoose: () => void;
}

/** One row. What was found can be looked at or heard where it is, and has the menu it has everywhere. */
function Entry(props: EntryProps): JSX.Element {
  const { studio } = props;
  return (
    <If when={props.row.is === "found" ? props.row.found : null} else={<Plain row={props.row} />}>
      {(found) => (
        <ContextMenu commands={commandsOfFound(studio, found(), props.onChoose)}>
          <View class="min-w-0 flex-1 flex-row items-center gap-3">
            <Thumb studio={studio} found={found()} />
            <View class="min-w-0 flex-1">
              <Text class="truncate text-body text-popover-foreground">{nameOf(props.row)}</Text>
              <Text class="truncate text-note text-faint">{aboutOf(found())}</Text>
            </View>
            <If when={SEEN.includes(found().kind) ? itemOf(found()) : null}>
              {(item) => (
                <If
                  when={HEARD.includes(item().kind)}
                  else={
                    <If when={props.chosen}>
                      <IconButton icon="expand" size="sm" label={t("Preview %{name}", { name: nameOf(props.row) })} keys="alt+enter" onPress={props.onPreview} />
                    </If>
                  }
                >
                  <Hearable studio={studio} item={item()} />
                </If>
              )}
            </If>
          </View>
        </ContextMenu>
      )}
    </If>
  );
}

/** The picture of it, or its sign. */
function Thumb(props: { studio: Studio; found: Found }): JSX.Element {
  const look = () => {
    const item = itemOf(props.found);
    return item === null || props.found.kind === "variable" || props.found.kind === "animation" ? null : lookOf(props.studio, item);
  };
  const icon = (): IconName => {
    const { kind, asset } = props.found;
    return kind === "asset" ? FILES[asset as FileKind].icon : KINDS[kind].icon;
  };
  return (
    <If
      when={look()?.shape ? look() : null}
      else={
        <View class="w-10 items-center">
          <Icon name={icon()} size="sm" class="tint-faint" />
        </View>
      }
    >
      {(look) => <Picture layers={look().layers} icon={icon()} face={look().shape === "face"} whole={look().shape === "thing"} class="h-8 w-10 rounded-(--radius-control)" />}
    </If>
  );
}

function Plain(props: { row: Row }): JSX.Element {
  const command = () => (props.row.is === "command" ? props.row.found.command : null);
  const icon = (): IconName | undefined => {
    if (command()?.checked) return "check";
    return props.row.is === "more" ? "chevronDown" : props.row.is === "way" ? "search" : command()?.icon;
  };
  const about = () => (props.row.is === "way" ? props.row.about : command()?.about);
  const keys = () => (props.row.is === "keys" ? props.row.keys : command()?.keys);
  return (
    <View class="min-w-0 flex-1 flex-row items-center gap-3">
      <View class="w-10 items-center">
        <If when={icon()}>{(icon) => <Icon name={icon()} size="sm" class={command()?.danger ? "tint-destructive" : command()?.checked ? "tint-accent" : "tint-faint"} />}</If>
      </View>
      <View class="min-w-0 flex-1">
        <Text class={`truncate text-body ${command()?.danger ? "text-destructive" : "text-popover-foreground"}`}>{nameOf(props.row)}</Text>
        <If when={about()}>{(about) => <Text class="truncate text-note text-faint">{about()}</Text>}</If>
      </View>
      <If when={keys()}>{(keys) => <Text class="shrink-0 pl-3 text-note text-muted-foreground">{keymap.label(keys())}</Text>}</If>
    </View>
  );
}

/** What can be done with it: what its list has for it, or the way there. */
function commandsOfFound(studio: Studio, found: Found, onChoose: () => void): Commands {
  const row: Row = { is: "found", id: "", group: "", found };
  const there = { label: doesOf(row), icon: "enter" as const, keys: "enter", run: onChoose };
  const item = itemOf(found);
  if (found.kind === "asset") {
    const entry = entryOf(studio, item!.kind, item!.key);
    return entry === null ? [there] : [there, null, ...commandsFor(studio, entry)];
  }
  if (item?.kind === "character" && item.expression !== undefined) {
    const card = studio.character(item.key);
    return card === undefined ? [there] : [there, null, ...commandsForFace(studio, card, item.expression)];
  }
  const { key, excerpt, title } = found;
  const about: Referent | null = found.kind === "lore" || found.kind === "glossary" ? { kind: "page", file: found.file! } : found.kind === "character" ? { kind: "person", name: key } : null;
  const name = ["scene", "label", "variable", "animation", "character"].includes(found.kind);
  return [
    there,
    ...(about === null ? [] : [{ label: t("Keep beside the script"), icon: "pin" as const, checked: studio.references.has(about), run: () => studio.references.keep(about, !studio.references.has(about)) }]),
    name
      ? { label: t("Copy its name"), icon: "label", run: () => copy(key, t("The name is on the clipboard")) }
      : { label: t("Copy the words"), icon: "label", run: () => copy(excerpt || pair(title, key), t("The words are on the clipboard")) },
  ];
}
