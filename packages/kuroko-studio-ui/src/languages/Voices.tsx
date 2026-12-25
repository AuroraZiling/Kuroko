import { type JSX, View } from "nsh";
import type { DataTableColumn } from "nsh/base";

import { FileDrop } from "../library/Files";
import { spaced } from "../library/items";
import type { VoiceLine } from "../native/types";
import type { Studio } from "../studio";
import { Empty, Icon, IconButton, Select, Table, Tabs, TextInput } from "../ui";
import { t } from "../words";
import { held, NARRATOR, type Recordings } from "./reviewing";
import { takeVoices } from "./takes";
import { Unnamed } from "./Unnamed";

/** From how many points on the list has room for the names of the files as well. */
const FILES = 460;

/** What is to be recorded in a language, by who says it, and what was. */
export function Voices(props: { studio: Studio; queue: Recordings; name: string; width: number }): JSX.Element {
  const { studio, queue } = props;
  const { listener } = studio;
  const { missing, query, sheet, sheets, lines, at } = queue;
  const listen = (index: number) => {
    const clip = lines()[index]?.clip;
    if (clip !== undefined) listener.toggle(clip);
  };
  const columns = (): DataTableColumn[] => [
    { key: "clip", title: "", width: 44, align: "center", fixed: true, renderCell: (cell) => <Clip studio={studio} line={lines()[cell.row]} /> },
    { key: "text", title: props.name, width: 144, grow: 1 },
    { key: "how", title: t("Expression"), width: 104, resizable: true, cellClass: "text-note text-muted-foreground" },
    { key: "id", title: t("Name of the file"), width: 128, resizable: true, cellClass: "text-note text-muted-foreground", hidden: props.width < FILES },
  ];
  const cells = () =>
    lines().map((line) => ({
      clip: "",
      text: line.text.replaceAll("\n", " "),
      how: line.expression === undefined ? "" : spaced(line.expression),
      id: line.id ?? "",
    }));
  const empty = (): { title: string; hint: string } =>
    sheet() === null
      ? { title: t("Nobody speaks yet"), hint: t("Lines that somebody says will be here to be recorded.") }
      : query().trim() !== ""
        ? { title: t("Nothing here has “%{words}”", { words: query().trim() }), hint: t("Another word may find it.") }
        : missing()
          ? { title: t("Everything is recorded"), hint: t("What is still without a voice would be here.") }
          : { title: t("Nothing is translated yet"), hint: t("What there is in %{name} will be here to be recorded.", { name: props.name }) };
  return (
    <FileDrop class="flex-1" over="bg-chosen" onFiles={(files) => files.length > 0 && takeVoices(studio, queue.language(), files)}>
      <View class="gap-2 border-b border-border px-3 pb-2.5">
        <TextInput label={t("Find a line")} icon="search" placeholder={t("Find")} value={query()} onInput={query.set} />
        <View class="flex-row items-center gap-2">
          <Select
            label={t("Who is recorded")}
            class="min-w-0 max-w-60 flex-1"
            options={sheets().map(({ speaker, name, recorded, lines }) => ({
              value: speaker ?? NARRATOR,
              title: `${speaker === null ? t("Narrator") : name} · ${recorded}/${lines.length}`,
            }))}
            value={sheet() === null ? null : (sheet()!.speaker ?? NARRATOR)}
            onChange={queue.speaker.set}
          />
          <Tabs
            look="quiet"
            size="sm"
            label={t("Which lines")}
            value={missing() ? "missing" : "all"}
            onChange={(value) => missing.set(value === "missing")}
            items={[
              { value: "all", label: t("All") },
              { value: "missing", label: t("To record") },
            ]}
          />
        </View>
      </View>
      <Unnamed studio={studio} what={t("Recordings are told apart by the ids of lines.")} />
      <If when={lines().length > 0} else={<Empty icon="mic" title={empty().title} hint={empty().hint} />}>
        <Table
          label={t("Lines to record in %{name}", { name: props.name })}
          ref={held(queue)}
          columns={columns()}
          rows={cells()}
          selected={at()}
          onSelect={(index) => queue.choose(index)}
          onOpen={listen}
        />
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
