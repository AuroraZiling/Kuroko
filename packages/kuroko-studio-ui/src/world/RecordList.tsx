import { type JSX, Scroll, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Collection, ContentRecord } from "../native/types";
import { Thumb } from "../script/AssetSelect";
import type { Studio } from "../studio";
import { type Commands, ContextMenu, Heading, Icon, IconButton, OPEN, RING, searching, SHUT, TextInput, Unfound } from "../ui";
import { phrases } from "../wording";
import { t, tn } from "../words";
import { collectionTitle, isAsked, move, openingFor, pictureOf, remove, says, useHere } from "./records";

/** What can be done with a record, by the same names wherever it is shown. */
export function commandsFor(studio: Studio, collection: Collection, record: ContentRecord): Commands {
  const { records, name } = collection;
  const at = records.indexOf(record);
  const opening = openingFor(studio, name);
  return [
    ...(isAsked(studio, name)
      ? [{ label: t("Use here"), about: opening === null ? t("The caret of the script is in no card that takes one") : t("In the card at the caret"), icon: "jump" as const, disabled: opening === null, run: () => useHere(studio, name, record.id) }, null]
      : []),
    { label: t("Move up"), icon: "up", disabled: at <= 0, run: () => move(studio, collection, record.id, -1) },
    { label: t("Move down"), icon: "down", disabled: at === -1 || at === records.length - 1, run: () => move(studio, collection, record.id, 1) },
    null,
    { label: t("Remove…"), icon: "trash", danger: true, run: () => remove(studio, name, record) },
  ];
}

/** The records of the collection that is open, in the order the game shows them. */
export function RecordList(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const { query, ref, clear } = searching();
  const open = () => studio.collectionOf(studio.collection() ?? "");
  const found = (collection: Collection) => collection.records.filter((record) => says(collection, record, query()));
  return (
    <If when={open()}>
      {(collection) => (
        <>
          <Heading title={collectionTitle(collection())}>
            <IconButton icon="plus" size="sm" label={t("Add to %{collection}", { collection: collectionTitle(collection()) })} onPress={() => studio.adding.set({ collection: collection().name })} />
          </Heading>
          <If when={collection().records.length > 0}>
            <View class="gap-2 px-3 pb-2">
              <TextInput label={t("Find in %{collection}", { collection: collectionTitle(collection()) })} ref={ref} icon="search" placeholder={t("Find")} value={query()} onInput={query.set} />
              <If when={found(collection()).length === 0}>
                <Unfound title={t("Nothing is called that.")} onClear={clear} class="px-1" />
              </If>
            </View>
          </If>
          <Scroll class="flex-1">
            <View class="gap-1 px-2 pb-6">
              <Each of={found(collection())} key={({ id }) => id}>
                {(record) => <Entry studio={studio} collection={collection()} record={record()} />}
              </Each>
              <Each of={collection().damaged} key={(file) => file}>
                {(file) => {
                  const problem = () => studio.snapshot().problems.find((problem) => problem.file === file());
                  return (
                    <View class="flex-row items-start gap-2 px-3 py-2">
                      <Icon name="warning" size="sm" class="mt-0.5 tint-warning" />
                      <View class="min-w-0 flex-1">
                        <Text class="text-note text-pretty text-foreground">{t("%{file} cannot be read. It is left as it is.", { file: file() })}</Text>
                        <If when={problem()}>{(problem) => <Text class="text-note text-pretty text-muted-foreground">{t("Line %{line}: %{message}", { line: problem().range.start.line + 1, message: problem().message })}</Text>}</If>
                      </View>
                    </View>
                  );
                }}
              </Each>
            </View>
          </Scroll>
        </>
      )}
    </If>
  );
}

function Entry(props: { studio: Studio; collection: Collection; record: ContentRecord }): JSX.Element {
  const { studio } = props;
  const chosen = () => studio.record() === props.record.id;
  const used = () => (props.record.uses === 0 ? null : tn(props.record.uses, "used at 1 place", "used at %{count} places"));
  return (
    <ContextMenu commands={commandsFor(studio, props.collection, props.record)}>
      <Base
        accessibilityLabel={phrases([props.record.title, used()])}
        accessibilityState={{ selected: chosen() }}
        onPress={() => studio.openRecord(props.collection.name, props.record.id)}
        class={`flex-row items-center gap-2.5 rounded-(--radius-card) px-3 py-2 transition-colors duration-120 ${RING} ${chosen() ? OPEN : SHUT}`}
      >
        <If when={props.collection.display.thumbnail}>
          <Thumb layers={pictureOf(studio, props.collection, props.record)} />
        </If>
        <View class="min-w-0 flex-1">
          <Text class={`truncate text-body text-foreground ${chosen() ? "font-semibold" : "font-medium"}`}>{props.record.title}</Text>
          <Text class="truncate text-note text-faint">{props.record.id}</Text>
        </View>
        <If when={props.record.uses > 0}>
          <Text class="shrink-0 text-note text-faint tabular-nums">{String(props.record.uses)}</Text>
        </If>
      </Base>
    </ContextMenu>
  );
}
