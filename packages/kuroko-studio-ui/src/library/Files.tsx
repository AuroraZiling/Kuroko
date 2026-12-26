// The files of the game: the pages of the Bible that have them, in groups that take more, and what can be done with one.

import { type Accessor, type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { droppedFiles, pickAsset } from "../files";
import type { AssetKind, MissingAsset } from "../native/types";
import type { Studio } from "../studio";
import { type Commands, Heading, IconButton, RING, searching, TextInput, Unfound } from "../ui";
import { t } from "../words";
import type { Placed } from "./arriving";
import { type FileKind, FILES } from "./items";

/** A file of the game: one that is there, or one the script asks for. */
export interface Entry {
  kind: FileKind;
  key: string;
  file: string | null;
  missing: MissingAsset | null;
}

/** The files of a kind that are called something like `query`: first those that are there. */
export function filesOf(studio: Studio, kind: FileKind, query = ""): Entry[] {
  const { assets, unresolved } = studio.snapshot();
  const words = query.trim().toLowerCase();
  const wanted = (asset: { kind: string | null; key: string }) =>
    asset.kind === kind && `${asset.key} ${asset.key.replaceAll("_", " ")}`.toLowerCase().includes(words);
  return [
    ...assets.filter(wanted).map(({ key, file }) => ({ kind, key, file, missing: null })),
    ...unresolved.filter(wanted).map((missing) => ({ kind, key: missing.key, file: null, missing })),
  ];
}

/** Asks for a file and takes it into the game: as `key`, or by its own name. What came of it. */
export async function bring(studio: Studio, kind: AssetKind, key: string | null): Promise<Placed | null> {
  const file = await pickAsset(kind);
  if (file === null) return null;
  const placed = await (key === null ? studio.bring(kind, [file]) : studio.replaceAsset(kind, key, file));
  return placed[0] ?? null;
}

/**
 * Asks for a file for one place that names an asset: one that has no file yet gets it, and otherwise the file comes in as
 * another asset, so that nothing else changes. What the place is to name; `null` when nothing came of it.
 */
export async function bringFor(studio: Studio, kind: AssetKind, value: string | null): Promise<string | null> {
  const there = value === null || studio.snapshot().assets.some((asset) => asset.kind === kind && asset.key === value);
  return (await bring(studio, kind, there ? null : value))?.key ?? null;
}

/** What can be done with a file of a list. */
export function commandsFor(studio: Studio, { kind, key, missing }: Entry): Commands {
  const put = { label: t("Insert at this line"), icon: "plus" as const, run: () => studio.hand.put({ kind, key }) };
  if (missing === null) {
    return [put, null, { label: t("Put another file in its place…"), icon: "export", run: () => void bring(studio, kind, key) }];
  }
  const { file, line } = missing;
  return [
    put,
    { label: t("Show where it is used"), icon: "scene", disabled: file === null, run: () => studio.go(file!, { line, column: 0 }) },
    null,
    { label: t("Import its file…"), icon: "export", run: () => void bring(studio, kind, key) },
  ];
}

export interface FileDropProps {
  /** Files are over it: how it shows that it takes them. */
  over: string;
  /** How it looks otherwise. */
  idle?: string;
  class?: string;
  /** How wide it may be, in points. */
  maxWidth?: number;
  onFiles: (files: string[]) => void;
  children: JSX.Element;
}

/** Takes files that are dragged out of the file manager. */
export function FileDrop(props: FileDropProps): JSX.Element {
  const over = signal(false);
  return (
    <View
      onFileDragEnter={() => over.set(true)}
      onFileDragLeave={() => over.set(false)}
      onFileDrop={({ uris }) => {
        over.set(false);
        props.onFiles(droppedFiles(uris));
      }}
      class={`transition-colors duration-120 ${props.class ?? ""} ${over() ? props.over : (props.idle ?? "")}`}
      style={props.maxWidth === undefined ? {} : { maxWidth: props.maxWidth }}
    >
      {props.children}
    </View>
  );
}

export interface ShelfProps {
  studio: Studio;
  title: string;
  kinds: readonly FileKind[];
  /** What stands below them, for what is looked for. */
  after?: (query: Accessor<string>) => JSX.Element;
  /** Draws the files of a kind. */
  children: (entries: Accessor<Entry[]>, kind: FileKind) => JSX.Element;
}

/** Everything of a few kinds that the game has, and what it still lacks. More is taken in here. */
export function Shelf(props: ShelfProps): JSX.Element {
  const { studio } = props;
  const { query, ref, clear } = searching();
  const none = () => query().trim() !== "" && props.kinds.every((kind) => filesOf(studio, kind, query()).length === 0);
  return (
    <View class="min-w-0 flex-1">
      <Heading title={props.title}>
        <TextInput class="w-56" label={t("Find a file")} icon="search" placeholder={t("Find")} ref={ref} value={query()} onInput={query.set} />
      </Heading>
      <If when={none()}>
        <Unfound title={t("Nothing is called that.")} onClear={clear} class="px-4 pb-2" />
      </If>
      <Scroll class="flex-1">
        <View class="@container gap-5 px-2 pt-1 pb-8">
          <Each of={props.kinds as FileKind[]} key={(kind) => kind}>
            {(kind) => {
              const entries = () => filesOf(studio, kind(), query());
              return (
                <If when={entries().length > 0 || query().trim() === ""}>
                  <FileDrop
                    class="rounded-(--radius-card) border border-dashed"
                    over="border-accent bg-chosen"
                    idle="border-transparent"
                    onFiles={(files) => void studio.bring(kind(), files)}
                  >
                    <View class="h-8 flex-row items-center gap-2 pr-0.5 pl-2">
                      <Text role="header" class="text-note font-semibold text-muted-foreground">{t(FILES[kind()].title)}</Text>
                      <Text class="flex-1 text-note text-faint tabular-nums">{entries().length || ""}</Text>
                      <IconButton
                        size="sm"
                        icon="plus"
                        label={t("Import into %{title}", { title: t(FILES[kind()].title).toLowerCase() })}
                        onPress={() => void bring(studio, kind(), null)}
                      />
                    </View>
                    <If when={entries().length === 0} else={props.children(entries, kind())}>
                      <Base
                        accessibilityLabel={t("Import the first %{one}", { one: t(FILES[kind()].one) })}
                        onPress={() => void bring(studio, kind(), null)}
                        class={`mx-1 mb-1 h-10 items-center justify-center rounded-(--radius-control) border border-dashed border-input transition-colors duration-120 hover:border-accent hover:bg-hover active:bg-press ${RING}`}
                      >
                        <Text class="text-note text-faint">{t("Drop files here, or choose them")}</Text>
                      </Base>
                    </If>
                  </FileDrop>
                </If>
              );
            }}
          </Each>
          {props.after?.(query)}
        </View>
      </Scroll>
    </View>
  );
}
