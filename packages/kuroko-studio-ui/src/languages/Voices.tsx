import { cleanup, type JSX, signal, Text, untracked, View } from "nsh";
import type { DataTableColumn } from "nsh/base";

import { pickAsset, pickFolder } from "../files";
import { FileDrop } from "../library/Files";
import { spaced } from "../library/items";
import type { GameLanguage, Takes, VoiceLine, VoiceSheet } from "../native/types";
import { StageSwitch } from "../shell/StageSwitch";
import type { Studio } from "../studio";
import { Button, complain, Empty, Icon, IconButton, say, Select, Table, Tabs } from "../ui";
import { t, tn } from "../words";
import { Unnamed } from "./Unnamed";

/** The narrator's place among the characters. */
const NARRATOR = "";

/** What is to be recorded in a language, by who says it, and what was. */
export function Voices(props: { studio: Studio; language: GameLanguage }): JSX.Element {
  const { studio } = props;
  const { tag, name, own } = untracked(() => props.language);
  const language = own ? null : tag;
  const { listener } = studio;
  cleanup(() => listener.stop());
  const sheets = () => studio.ask<VoiceSheet[]>((project) => project.voices(language));
  const speakers = () => sheets().filter(({ speaker, lines }) => speaker !== null || lines.some(({ wanted }) => wanted));
  const wanted = signal<string | null>(null);
  const missing = signal(false);
  const sheet = () => speakers().find(({ speaker }) => (speaker ?? NARRATOR) === wanted()) ?? speakers()[0] ?? null;
  const lines = () => (sheet()?.lines ?? []).filter(({ clip, text }) => text !== "" && !(missing() && clip !== undefined));
  const chosen = signal<string | null>(null);
  const keyOf = (line: VoiceLine) => line.key ?? `${line.file}:${line.line}`;
  const at = () => {
    const index = lines().findIndex((line) => keyOf(line) === chosen());
    return index < 0 ? null : index;
  };
  const line = () => (at() === null ? null : lines()[at()!]!);
  const choose = (index: number) => {
    const next = lines()[index];
    if (next === undefined) return;
    chosen.set(keyOf(next));
    const place = { line: next.line - 1, column: 0 };
    studio.follow(next.file, place);
    studio.look(next.file, place);
  };
  const listen = (index: number) => {
    const clip = lines()[index]?.clip;
    if (clip !== undefined) listener.toggle(clip);
  };
  const take = (from: readonly string[], key: string | null = null) => {
    const takes = studio.takeIn<Takes>(t("The recordings were not taken in"), (project) => project.importVoices(language, [...from], key));
    if (takes !== null) report(takes);
  };
  const takeFolder = async () => {
    const from = await pickFolder(t("Where the recordings are"), t("Take them in"));
    if (from !== null) take([from]);
  };
  const write = async (speaker: string | null) => {
    const to = await pickFolder(t("Where to write what is to be read"), t("Write it here"));
    if (to === null) return;
    try {
      const files = studio.project.writeVoices(language, to, speaker, missing());
      say({
        kind: "done",
        title: files === 0 ? t("There is nothing to record") : tn(files, "One file is written", "%{count} files are written"),
        detail: files === 0 ? undefined : to,
      });
    } catch (error) {
      complain(t("Nothing was written"), error);
    }
  };
  const columns = (): DataTableColumn[] => [
    { key: "clip", title: "", width: 44, align: "center", renderCell: (cell) => <Clip studio={studio} line={lines()[cell.row]} /> },
    { key: "text", title: name, width: 200, grow: 1 },
    { key: "how", title: t("Expression"), width: 112, resizable: true },
    { key: "id", title: t("Name of the file"), width: 168, resizable: true, cellClass: "text-note text-muted-foreground" },
  ];
  const cells = () =>
    lines().map((line) => ({
      clip: "",
      text: line.text.replaceAll("\n", " "),
      how: line.expression === undefined ? "" : spaced(line.expression),
      id: line.id ?? "",
    }));
  return (
    <FileDrop class="flex-1" over="bg-chosen" onFiles={(files) => files.length > 0 && take(files)}>
      <View class="min-h-12 flex-row flex-wrap items-center gap-2 border-b border-border px-3 py-1.5">
        <Select
          label={t("Who is recorded")}
          class="w-52"
          options={speakers().map(({ speaker, name, recorded, lines }) => ({
            value: speaker ?? NARRATOR,
            title: `${speaker === null ? t("Narrator") : name} · ${recorded}/${lines.length}`,
          }))}
          value={sheet() === null ? null : (sheet()!.speaker ?? NARRATOR)}
          onChange={wanted.set}
        />
        <Tabs
          label={t("Which lines")}
          value={missing() ? "missing" : "all"}
          onChange={(value) => missing.set(value === "missing")}
          items={[
            { value: "all", label: t("All") },
            { value: "missing", label: t("To record") },
          ]}
        />
        <View class="flex-1" />
        <Button size="sm" icon="export" hint={t("A table and a page to read from, for each voice")} onPress={() => void write(null)}>
          {t("Write what to read…")}
        </Button>
        <Button size="sm" icon="mic" hint={t("A folder with files that are called after the ids of their lines")} onPress={() => void takeFolder()}>
          {t("Take recordings in…")}
        </Button>
        <StageSwitch />
      </View>
      <Unnamed studio={studio} what={t("Recordings are told apart by the ids of lines.")} />
      <If
        when={lines().length > 0}
        else={
          <Empty
            icon="mic"
            title={sheet() === null ? t("Nobody speaks yet") : missing() ? t("Everything is recorded") : t("Nothing is translated yet")}
            hint={sheet() === null ? t("Lines that somebody says will be here to be recorded.") : missing() ? t("What is still without a voice would be here.") : t("What there is in %{name} will be here to be recorded.", { name })}
          />
        }
      >
        <Table label={t("Lines to record in %{name}", { name })} columns={columns()} rows={cells()} selected={at()} onSelect={choose} onOpen={listen} />
      </If>
      <If when={line()}>
        {(line) => (
          <Details studio={studio} line={line()} onTake={(from) => take([from], line().key)} />
        )}
      </If>
    </FileDrop>
  );
}

/** Whether a line has its recording, which can be listened to. */
function Clip(props: { studio: Studio; line: VoiceLine | undefined }): JSX.Element {
  const { listener } = props.studio;
  const clip = () => props.line?.clip;
  return (
    <If
      when={clip()}
      else={
        <View accessibilityLabel={t("still to be recorded")} class="items-center">
          <Icon name="minus" size="sm" class="tint-faint" />
        </View>
      }
    >
      {(clip) => (
        <IconButton
          size="sm"
          icon={listener.heard() === clip() ? "stop" : "play"}
          label={listener.heard() === clip() ? t("Stop it") : t("Listen to it")}
          pressed={listener.heard() === clip()}
          onPress={() => listener.toggle(clip())}
        />
      )}
    </If>
  );
}

/** One line in full, and a recording of it alone. */
function Details(props: { studio: Studio; line: VoiceLine; onTake: (from: string) => void }): JSX.Element {
  const choose = async () => {
    const from = await pickAsset("voice");
    if (from !== null) props.onTake(from);
  };
  return (
    <View role="group" accessibilityLabel={t("The line")} class="gap-2 border-t border-border bg-card px-4 pt-3 pb-4">
      <If when={props.line.before}>
        {(before) => <Text class="text-note text-pretty text-faint">{before()}</Text>}
      </If>
      <Text class="text-lead text-pretty text-foreground">{props.line.text}</Text>
      <View class="flex-row items-center gap-3">
        <Text class="flex-1 truncate text-note text-muted-foreground">
          {props.line.clip ?? (props.line.key === null ? t("It has no id yet.") : t("Its recording will be %{file}", { file: `assets/audio/voice/${props.line.key}` }))}
        </Text>
        <Button size="sm" icon="mic" disabled={props.line.key === null} onPress={() => void choose()}>
          {props.line.clip === undefined ? t("Choose its recording…") : t("Another recording…")}
        </Button>
      </View>
    </View>
  );
}

/** Says what taking recordings in did. */
function report(takes: Takes): void {
  const count = Object.keys(takes.taken).length;
  const { unknown = [], earlier = [] } = takes;
  const details = [
    unknown.length > 0 && t("No line is called %{names}.", { names: unknown.slice(0, 4).join(", ") + (unknown.length > 4 ? "…" : "") }),
    earlier.length > 0 && tn(earlier.length, "One earlier take was left out.", "%{count} earlier takes were left out."),
    takes.turned_on && t("From now on lines find their voices by themselves."),
  ].filter(Boolean);
  say({
    kind: "done",
    title: count === 0 ? t("No recording was taken in") : tn(count, "One recording is in the game", "%{count} recordings are in the game"),
    detail: details.length > 0 ? details.join(" ") : undefined,
  });
}
