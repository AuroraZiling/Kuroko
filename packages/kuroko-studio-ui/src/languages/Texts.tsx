import { type JSX, Text, View } from "nsh";
import type { DataTableColumn } from "nsh/base";

import type { TextRow } from "../native/types";
import type { Studio } from "../studio";
import { Button, Empty, Icon, Table, Tabs, TextInput } from "../ui";
import { listed } from "../wording";
import { t, tn, w } from "../words";
import { belongs, type Filter, held, type Texts as Queue } from "./reviewing";
import { Unnamed } from "./Unnamed";

/** From how many points on the list has room for the translations as well. */
const BOTH = 460;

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
  record: w("Content"),
  menu: w("Menu"),
};

export const who = (row: TextRow) => row.speaker ?? t(KINDS[row.kind]);

/** The texts of a translation, one of which is written beside them. What is left to do about each stands before it. */
export function Texts(props: { studio: Studio; queue: Queue; name: string; width: number }): JSX.Element {
  const { studio, queue } = props;
  const { filter, query, rows, shown, at } = queue;
  const count = (which: Filter) => rows().filter((row) => belongs(row, which)).length;
  const numbered = (label: string, number: number) => (number === 0 ? label : `${label} ${number}`);
  const columns = (): DataTableColumn[] => [
    { key: "state", title: "", width: 40, align: "center", fixed: true, renderCell: (cell) => <State row={shown()[cell.row]} /> },
    { key: "who", title: t("Who"), width: 92, resizable: true, cellClass: "text-note text-muted-foreground" },
    { key: "source", title: t("Script"), width: 140, grow: 1, resizable: true },
    { key: "text", title: props.name, width: 140, grow: 1, resizable: true, hidden: props.width < BOTH },
  ];
  const cells = () => shown().map((row) => ({ state: "", who: who(row), source: flat(row.source), text: flat(row.text) }));
  return (
    <>
      <View class="gap-2 border-b border-border px-3 pb-2.5">
        <TextInput label={t("Find a text")} icon="search" placeholder={t("Find")} value={query()} onInput={query.set} />
        <View class="flex-row">
          <Tabs
            look="quiet"
            size="sm"
            label={t("Which texts")}
            value={filter()}
            onChange={filter.set}
            items={[
              { value: "all", label: t("All") },
              { value: "todo", label: numbered(t("To translate"), count("todo")) },
              { value: "changed", label: numbered(t("Changed"), count("changed")) },
              { value: "wrong", label: numbered(t("To check"), count("wrong")) },
            ]}
          />
        </View>
      </View>
      <Unnamed studio={studio} what={t("Translations hold on to the ids of lines.")} />
      <If
        when={shown().length > 0}
        else={
          <Nothing
            rows={rows()}
            filter={filter()}
            query={query().trim()}
            elsewhere={rows().filter((row) => queue.matches(row)).length}
            onClear={() => query.set("")}
            onAll={() => filter.set("all")}
          />
        }
      >
        <Table
          label={t("Texts in %{name}", { name: props.name })}
          ref={held(queue)}
          columns={columns()}
          rows={cells()}
          selected={at()}
          onSelect={(index) => queue.choose(index)}
          onOpen={(index) => queue.open(index)}
        />
      </If>
    </>
  );
}

/** What a filter is called, and what it says while nothing is under it. */
const NOTHING: Record<Exclude<Filter, "all">, { name: string; title: string }> = {
  todo: { name: w("To translate"), title: w("Nothing is left to translate") },
  changed: { name: w("Changed"), title: w("Nothing has changed since it was translated") },
  wrong: { name: w("To check"), title: w("Nothing is wrong with the translations") },
};

interface NothingProps {
  rows: readonly TextRow[];
  filter: Filter;
  /** What is looked for. */
  query: string;
  /** How many texts have it, whatever the filter. */
  elsewhere: number;
  onClear: () => void;
  onAll: () => void;
}

/** In place of the list: why nothing is in it, and the way to what there is. */
function Nothing(props: NothingProps): JSX.Element {
  const count = (filter: Filter) => props.rows.filter((row) => belongs(row, filter)).length;
  const state = () => {
    if (props.rows.length === 0) return { icon: "languages" as const, title: t("There is nothing to translate yet"), hint: t("What the script says will be here.") };
    if (count(props.filter) > 0) {
      const { filter, elsewhere } = props;
      return {
        icon: "search" as const,
        title: t("Nothing here has “%{words}”", { words: props.query }),
        hint: filter === "all" ? t("Another word may find it.") : elsewhere === 0 ? t("No other text has it either.") : tn(elsewhere, "One text under “All” has it.", "%{count} texts under “All” have it."),
        searched: true,
      };
    }
    const left = (["todo", "changed", "wrong"] as const).filter((filter) => count(filter) > 0);
    if (left.length === 0) return { icon: "check" as const, title: t("Everything is translated"), hint: t("Every text is as the script has it now, and nothing is wrong with any.") };
    const { title } = NOTHING[props.filter as "todo"];
    return { icon: "check" as const, title: t(title), hint: t("There is still something under %{filters}.", { filters: listed(left.map((filter) => `“${t(NOTHING[filter].name)}”`)) }) };
  };
  return (
    <Empty icon={state().icon} title={state().title} hint={state().hint}>
      <If when={state().searched}>
        <View class="flex-row flex-wrap justify-center gap-2">
          <Button size="sm" onPress={props.onClear}>{t("Clear the search")}</Button>
          <If when={props.filter !== "all" && props.elsewhere > 0}>
            <Button size="sm" variant="ghost" onPress={props.onAll}>{t("Look in all of them")}</Button>
          </If>
        </View>
      </If>
    </Empty>
  );
}

/** Whether something is still to be done about a text. */
function State(props: { row: TextRow | undefined }): JSX.Element {
  const wrong = () => (props.row?.problems ?? []).length > 0;
  return (
    <If when={props.row}>
      {(row) => (
        <View
          accessibilityLabel={wrong() ? t("To check") : row().state === "missing" ? t("To translate") : row().state === "outdated" ? t("The script has changed") : t("Done")}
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
