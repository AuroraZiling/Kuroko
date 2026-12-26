import { type Accessor, type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Collection, ContentRecord, GameLanguage, Json, RecordField, RecordUse, TextRow } from "../native/types";
import { AskedField, type Given } from "../script/Asked";
import { askedOfField, callTitle } from "../script/asking";
import { Folded } from "../script/Folded";
import type { Studio } from "../studio";
import { languagesOf } from "../languages/tongues";
import { Button, complain, Dialog, Empty, Field, Icon, MoreButton, RING, Section, TextInput } from "../ui";
import { t, tn } from "../words";
import { collectionTitle, isAsked, openingFor, partOf, placesTold, useHere } from "./records";
import { commandsFor } from "./RecordList";

/** The record that is open: what it says, how that reads in other languages, and where it is used. */
export function RecordPage(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const collection = () => studio.collectionOf(studio.collection() ?? "");
  const open = () => {
    const now = collection();
    const record = now?.records.find(({ id }) => id === studio.record());
    return now && record ? [{ collection: now, record }] : [];
  };
  return (
    <>
      <Each of={open()} key={({ collection, record }) => `${collection.name}/${record.id}`}>
        {(now) => <Card studio={studio} collection={() => now().collection} record={() => now().record} />}
      </Each>
      <If when={open().length === 0}>
        <If
          when={collection()}
          else={<Empty icon="book" title={t("The game's screens have no content of their own")} hint={t("A screen that declares a collection has its records here, to be written without its code.")} />}
        >
          {(collection) => (
            <Empty icon="book" title={t("Nothing is in %{collection} yet", { collection: collectionTitle(collection()) })} hint={collection().description ?? t("What is added here is shown by %{screen}.", { screen: callTitle(collection().call) })}>
              <Button variant="primary" icon="plus" onPress={() => studio.adding.set({ collection: collection().name })}>{t("Add one||to a list")}</Button>
            </Empty>
          )}
        </If>
      </If>
    </>
  );
}

interface CardProps {
  studio: Studio;
  collection: Accessor<Collection>;
  record: Accessor<ContentRecord>;
}

function Card(props: CardProps): JSX.Element {
  const { studio, collection, record } = props;
  const naming = signal(false);
  const opening = () => openingFor(studio, collection().name);
  const shared = () =>
    record().uses > 1
      ? t("%{count} places name this. What is changed here changes in all of them; for one of them alone, choose another record there.", { count: record().uses })
      : t("What is changed here changes wherever it is shown.");
  return (
    <Scroll class="flex-1">
      <View class="w-full max-w-190 gap-9 px-7 py-6">
        <View class="gap-3">
          <View class="flex-row items-center gap-2">
            <View class="min-w-0 flex-1 gap-0.5">
              <Text role="header" class="truncate text-title font-semibold text-foreground">{record().title}</Text>
              <Text class="truncate text-note text-faint">{`${record().id} · ${record().file}`}</Text>
            </View>
            <If when={isAsked(studio, collection().name)}>
              <Button
                variant="primary"
                icon="jump"
                disabled={opening() === null}
                hint={opening() === null ? t("The caret of the script is in no card that takes one") : t("In the card at the caret, and only there")}
                onPress={() => useHere(studio, collection().name, record().id)}
              >
                {t("Use here")}
              </Button>
            </If>
            <MoreButton
              label={t("What to do with %{name}", { name: record().title })}
              commands={[{ label: t("Another id…"), icon: "label", run: () => naming.set(true) }, ...commandsFor(studio, collection(), record())]}
            />
          </View>
          <Text class="text-note text-pretty text-muted-foreground">{shared()}</Text>
        </View>
        <View role="group" accessibilityLabel={t("What it says")} class="gap-3">
          <Each of={collection().fields} key={(field) => JSON.stringify(field)}>
            {(field) => <Value studio={studio} collection={collection().name} record={record} field={field()} />}
          </Each>
        </View>
        <Translations studio={studio} collection={collection} record={record} />
        <Uses studio={studio} collection={collection} record={record} />
      </View>
      <If when={naming()}>
        <Renaming studio={studio} collection={collection()} record={record()} onClose={() => naming.set(false)} />
      </If>
    </Scroll>
  );
}

/** What a record has in a field, for the controls that a script's values have too. */
export function ofRecord(field: RecordField, value: () => Json | null, set: (value: Json) => void): Given {
  return {
    text: () => {
      const now = value();
      return now === null ? null : typeof now === "string" ? now : JSON.stringify(now);
    },
    value,
    variable: () => null,
    open: false,
    put: set,
    write: (text) => {
      if (text === null || field.type !== "list") return set(text);
      try {
        set(JSON.parse(text) as Json);
      } catch (error) {
        complain(t("Not a value of this type."), error);
      }
    },
  };
}

function Value(props: { studio: Studio; collection: string; record: Accessor<ContentRecord>; field: RecordField }): JSX.Element {
  const { studio, collection, record, field } = props;
  const given = ofRecord(
    field,
    () => record().values[field.name] ?? null,
    (value) => void studio.setRecord(collection, record().id, field.name, value),
  );
  return <AskedField studio={studio} asked={askedOfField(field)} given={given} />;
}

// In other languages

function Translations(props: CardProps): JSX.Element {
  const { studio, collection, record } = props;
  const texts = () => collection().fields.filter(({ localized }) => localized);
  const others = () => languagesOf(studio).filter(({ own }) => !own);
  return (
    <If when={texts().length > 0}>
      <Section title={t("In other languages")} hint={t("What is not translated yet shows as it is written above.")}>
        <View class="gap-2">
          <If when={others().length === 0}>
            <Button size="sm" icon="languages" class="self-start" onPress={() => studio.open("languages")}>{t("Add a language")}</Button>
          </If>
          <Each of={others()} key={({ tag }) => tag}>
            {(language) => (
              <If when={!language().damaged} else={<Text class="text-note text-warning">{t("%{file} cannot be read. It is left as it is.", { file: `locales/${language().tag}.json` })}</Text>}>
                <Tongue studio={studio} collection={collection} record={record} language={language()} />
              </If>
            )}
          </Each>
        </View>
      </Section>
    </If>
  );
}

function Tongue(props: CardProps & { language: GameLanguage }): JSX.Element {
  const { studio, collection, record } = props;
  const { tag, name } = props.language;
  const start = () => `record:${collection().name}/${record().id}/`;
  const rows = () => studio.ask<TextRow[]>((project) => project.texts(tag)).filter(({ key }) => key.startsWith(start()));
  const left = () => rows().filter(({ state }) => state !== "done").length;
  const titleOf = (key: string) => {
    const field = collection().fields.find(({ name }) => name === key.slice(start().length));
    return field === undefined ? key : askedOfField(field).title;
  };
  return (
    <Folded id={`record:${tag}`} title={name} usual says={left() === 0 ? t("Everything is translated") : tn(left(), "1 text to do", "%{count} texts to do")}>
      <View class="gap-3">
        <Each of={rows()} key={({ key }) => key}>
          {(row) => {
            const { key } = row();
            const label = () => t("%{label} in %{language}", { label: titleOf(key), language: name });
            const lines = () => row().source.includes("\n") || collection().fields.some((field) => field.multiline && key.endsWith(`/${field.name}`));
            return (
              <View class="gap-1.5">
                <Field layout="row" label={titleOf(key)} hint={row().state === "missing" ? row().source : undefined}>
                  <TextInput label={label()} rows={lines() ? 2 : undefined} value={row().text} placeholder={t("Not translated yet")} keep={(text) => studio.translate(tag, key, text)} />
                </Field>
                <If when={row().was}>
                  {(was) => (
                    <View class="ml-31 flex-row items-center gap-2.5 rounded-(--radius-control) bg-muted px-2.5 py-2">
                      <Icon name="warning" size="sm" class="tint-warning" />
                      <Text class="flex-1 text-note text-pretty text-muted-foreground">{t("It said before: %{was}", { was: was() })}</Text>
                      <Button size="sm" onPress={() => studio.confirmText(tag, key)}>{t("It is still right")}</Button>
                    </View>
                  )}
                </If>
              </View>
            );
          }}
        </Each>
      </View>
    </Folded>
  );
}

// Where it is used

function Uses(props: CardProps): JSX.Element {
  const { studio, collection, record } = props;
  const uses = () => {
    studio.revision();
    return studio.recordUses(collection().name, record().id);
  };
  return (
    <Section title={t("Where it is used")}>
      <View class="gap-4">
        <If when={uses().places.length > 0} else={<Text class="text-note text-pretty text-faint">{t("Nothing names it.")}</Text>}>
          <Places studio={studio} places={uses().places} />
        </If>
        <If when={uses().whole.length > 0}>
          <View class="gap-1">
            <Text class="text-note text-pretty text-muted-foreground">{t("These show the whole collection, or choose from it as the story goes. Any of it can come up there.")}</Text>
            <Places studio={studio} places={uses().whole} />
          </View>
        </If>
      </View>
    </Section>
  );
}

function Places(props: { studio: Studio; places: readonly RecordUse[] }): JSX.Element {
  const { studio } = props;
  return (
    <View class="-mx-2">
      <Each of={[...props.places]} key={({ file, line, by }) => `${file}:${line}:${by}`}>
        {(use) => (
          <Base
            accessibilityLabel={t("%{scene}, line %{line}: %{words}", { scene: partOf(studio, use().file), line: use().line + 1, words: use().words })}
            onPress={() => studio.go(use().file, { line: use().line, column: 0 })}
            class={`min-h-8 flex-row items-center gap-3 rounded-(--radius-control) px-2 py-1 hover:bg-hover active:bg-press ${RING}`}
          >
            <Icon name={use().by === "result" ? "branch" : "eye"} size="xs" class="tint-faint" />
            <Text class="min-w-0 flex-1 truncate text-note text-foreground">{use().words}</Text>
            <Text class="max-w-48 shrink-0 truncate text-note text-faint">{partOf(studio, use().file)}</Text>
          </Base>
        )}
      </Each>
    </View>
  );
}

const ID = /^[\p{L}\p{N}_-]+$/u;

/** What is wrong with an id for a record of this collection; `null` for one that is free. */
export function wrongId({ records }: Collection, id: string): string | null {
  if (id === "") return null;
  if (!ID.test(id)) return t("Letters, digits, _ and - only.");
  return records.some((record) => record.id.toLowerCase() === id.toLowerCase()) ? t("There is one of this name already.") : null;
}

function Renaming(props: { studio: Studio; collection: Collection; record: ContentRecord; onClose: () => void }): JSX.Element {
  const { studio } = props;
  const { name } = props.collection;
  const { id, title } = props.record;
  const next = signal(id);
  const { places, whole } = studio.recordUses(name, id);
  const problem = () => (next().trim() === id ? null : wrongId(props.collection, next().trim()));
  const impact = [
    places.length === 0 ? t("Nothing names it.") : `${t("These get the new id too, with its translations:")}\n${placesTold(studio, places)}`,
    ...(whole.length > 0 ? [t("A screen that looks for the old id in its own code has to be changed there.")] : []),
  ];
  return (
    <Dialog
      open
      title={t("Another id for %{name}", { name: title })}
      message={impact.join("\n")}
      action={t("Rename")}
      disabled={problem() !== null || next().trim() === "" || next().trim() === id}
      onClose={props.onClose}
      onConfirm={() => studio.renameRecord(name, id, next().trim()) && props.onClose()}
    >
      <Field label={t("Id")} problem={problem()} hint={t("What scripts call it. Players never see it.")}>
        <TextInput label={t("Id")} autoFocus mono value={next()} onInput={next.set} />
      </Field>
    </Dialog>
  );
}
