import { type JSX, Text, View } from "nsh";

import type { ContentRecord } from "../native/types";
import type { Studio } from "../studio";
import { IconButton, say, Suggest } from "../ui";
import { t, tn } from "../words";
import { collectionTitle, pictureOf } from "../world/records";
import { Thumb } from "./AssetSelect";

export interface RecordSelectProps {
  studio: Studio;
  label: string;
  collection: string;
  /** The id of the record. */
  value: string | null;
  required: boolean;
  placeholder?: string;
  onChange: (id: string | null) => void;
}

/**
 * One record of a collection. Another one is chosen here for this place alone; the record itself is changed in the Bible,
 * for every place that uses it.
 */
export function RecordSelect(props: RecordSelectProps): JSX.Element {
  const { studio } = props;
  const collection = () => studio.collectionOf(props.collection);
  const records = () => collection()?.records ?? [];
  const now = (): ContentRecord | null => records().find(({ id }) => id === props.value) ?? null;
  const pictured = () => collection()?.display.thumbnail !== undefined;
  const picture = (id: string) => {
    const record = studio.recordOf(props.collection, id);
    return collection() === null || record === null ? [] : pictureOf(studio, collection()!, record);
  };
  const add = (title = "") => studio.adding.set({ collection: props.collection, title, then: (id) => props.onChange(id) });
  const choose = (id: string) => {
    const known = records().find((record) => record.id === id);
    // Words that name nothing here are what a new one is called.
    if (known === undefined) return add(id);
    // It may have gone while the list was open.
    studio.readDisk();
    if (studio.recordOf(props.collection, id) !== null) return props.onChange(id);
    say({ kind: "problem", title: t("Nothing was written"), detail: t("The game has no %{id} anymore.", { id: known.title }) });
  };
  const says = () => {
    const record = now();
    if (props.value === null) return null;
    if (record === null) return { wrong: true, text: t("There is no %{id} in %{collection}.", { id: props.value, collection: collection() === null ? props.collection : collectionTitle(collection()!) }) };
    return record.uses > 1 ? { wrong: false, text: tn(record.uses, "Used at 1 place.", "Shared by %{count} places.") } : null;
  };
  return (
    <View class="gap-1">
      <View class="flex-row items-center gap-1">
        <Suggest
          class="flex-1"
          label={props.label}
          lead={pictured() ? (option) => <Thumb layers={picture(option.value)} /> : undefined}
          options={records().map(({ id, title }) => ({ value: id, title }))}
          value={props.value ?? ""}
          placeholder={props.placeholder ?? t("Choose or name a new one")}
          onChange={choose}
        />
        <If when={now()}>
          {(record) => <IconButton size="sm" icon="book" label={t("Edit %{name} for every place", { name: record().title })} onPress={() => studio.openRecord(props.collection, record().id)} />}
        </If>
        <IconButton size="sm" icon="plus" label={t("Make a new one for %{label}", { label: props.label })} onPress={() => add()} />
        <If when={!props.required && props.value !== null}>
          <IconButton size="sm" icon="close" label={t("Leave out %{name}", { name: props.label })} onPress={() => props.onChange(null)} />
        </If>
      </View>
      <If when={says()}>
        {(told) => <Text class={`text-note text-pretty ${told().wrong ? "text-destructive" : "text-faint"}`}>{told().text}</Text>}
      </If>
    </View>
  );
}
