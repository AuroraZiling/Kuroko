import { type JSX, signal, View } from "nsh";

import type { Json } from "../native/types";
import { AskedField } from "../script/Asked";
import { askedOfField, startOf } from "../script/asking";
import type { Adding, Studio } from "../studio";
import { Dialog, Field, TextInput } from "../ui";
import { t } from "../words";
import { ofRecord, wrongId } from "./RecordPage";
import { collectionTitle } from "./records";

/** Asks what a new record says, wherever it was asked for. */
export function AddRecord(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const asked = () => {
    const now = studio.adding();
    return now !== null && studio.collectionOf(now.collection) !== null ? [now] : [];
  };
  return (
    <Each of={asked()} key={(asking) => asking}>
      {(asking) => <Form studio={studio} asking={asking()} />}
    </Each>
  );
}

function Form(props: { studio: Studio; asking: Adding }): JSX.Element {
  const { studio } = props;
  const { collection: name, title: called = "", then } = props.asking;
  // While the files are changed it may be gone for a moment.
  let last = studio.collectionOf(name)!;
  const collection = () => (last = studio.collectionOf(name) ?? last);
  const { fields, display } = collection();
  const titled = fields.find((field) => field.name === display.title);
  const title = signal(called);
  /** What was typed as its id; until then it follows the title. */
  const typed = signal<string | null>(null);
  const suggested = () => {
    studio.revision();
    return title().trim() === "" ? "" : studio.project.suggestRecord(name, title().trim());
  };
  const id = () => (typed() ?? suggested()).trim();
  // A picture or a sound begins as one that is still to be made, called like the record.
  const others = fields.filter((field) => field !== titled && !field.optional && field.type !== "asset");
  const values = signal<{ [field: string]: Json }>(
    Object.fromEntries(others.map((field) => [field.name, startOf(studio.snapshot(), null, askedOfField(field))])),
  );
  const close = () => studio.adding.set(null);
  const add = () => {
    const made = titled === undefined ? values() : { [titled.name]: title().trim(), ...values() };
    const added = id();
    // Where it is made for a card of the script, that is one change with it.
    const joined = then !== undefined && studio.view() === "write";
    const done = joined
      ? studio.together(t("It was not made"), (project) => project.addRecord(name, added, made), () => then(added))
      : studio.addRecord(name, added, made);
    if (!done) return;
    close();
    if (joined) return;
    if (then) then(added);
    else studio.openRecord(name, added);
  };
  return (
    <Dialog
      open
      wide={others.length > 3}
      title={t("Add to %{collection}", { collection: collectionTitle(collection()) })}
      action={t("Add")}
      disabled={id() === "" || wrongId(collection(), id()) !== null || (titled !== undefined && title().trim() === "")}
      onClose={close}
      onConfirm={add}
    >
      <View class="gap-3">
        <If when={titled}>
          {(field) => (
            <Field layout="row" label={askedOfField(field()).title}>
              <TextInput label={askedOfField(field()).title} autoFocus value={title()} onInput={title.set} />
            </Field>
          )}
        </If>
        <Field layout="row" label={t("Id")} problem={wrongId(collection(), id())} hint={t("What scripts call it. Players never see it.")}>
          <TextInput label={t("Id")} mono autoFocus={titled === undefined} value={id()} onInput={(next) => typed.set(next === suggested() ? null : next)} />
        </Field>
        <Each of={others} key={(field) => field.name}>
          {(field) => {
            const one = field();
            return (
              <AskedField
                studio={studio}
                asked={askedOfField(one)}
                given={ofRecord(one, () => values()[one.name] ?? null, (value) => values.update((now) => ({ ...now, [one.name]: value })))}
              />
            );
          }}
        </Each>
      </View>
    </Dialog>
  );
}
