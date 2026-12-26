import { type JSX, signal, Text, untracked, View } from "nsh";

import type { OwnCall } from "../native/types";
import type { Studio } from "../studio";
import { Button, Dialog, IconButton, TextInput } from "../ui";
import { t } from "../words";
import { readValue, show } from "../world/VariableForm";
import { AnswerInput } from "./AnswerInput";
import { callTitle } from "./asking";
import { recordsOf } from "./ways";

interface Row {
  key: number;
  text: string;
  name: string;
}

/** Everything that one of the game's screens can answer, to be tried on the stage and by playtests. */
export function Answers(props: { studio: Studio; call: OwnCall; onClose: () => void }): JSX.Element {
  const { studio } = props;
  const call = untracked(() => props.call);
  const type = call.returns!;
  let made = 0;
  const row = (text: string, name = ""): Row => ({ key: (made += 1), text, name });
  const rows = signal<Row[]>(call.results.map(({ value, name }) => row(show(value), name ?? "")));
  const set = (key: number, changed: Partial<Row>) => rows.update((all) => all.map((one) => (one.key === key ? { ...one, ...changed } : one)));
  const values = () => rows().map(({ text }) => readValue(type, text));
  const wrong = (at: number): string | null => {
    const value = values()[at];
    if (value === undefined) return t("Not a value of this type.");
    if (values().findIndex((other) => JSON.stringify(other) === JSON.stringify(value)) < at) return t("It is there already.");
    const name = rows()[at]!.name.trim();
    return name !== "" && rows().findIndex((other) => other.name.trim() === name) < at ? t("There is one of this name already.") : null;
  };
  const first = (at: number) => rows.update((all) => [all[at]!, ...all.filter((_, index) => index !== at)]);
  const save = () => {
    const answers = rows().map(({ name }, at) => ({ value: values()[at]!, name: name.trim() || null }));
    if (studio.setAnswers(call.target, answers)) props.onClose();
  };
  return (
    <Dialog
      open
      wide
      title={t("What %{screen} can answer", { screen: callTitle(call.target) })}
      message={t("The stage and playtests try these. The first is the usual one.")}
      action={t("Save")}
      disabled={rows().length === 0 || rows().some((_, at) => wrong(at) !== null)}
      onClose={props.onClose}
      onConfirm={save}
    >
      <View class="gap-2">
        <View class="flex-row gap-2">
          <Text class="flex-1 text-note font-medium text-muted-foreground">{t("Answer")}</Text>
          <Text class="flex-1 text-note font-medium text-muted-foreground">{t("What writers call it")}</Text>
          <View class="w-18" />
        </View>
        <Each of={rows()} key={({ key }) => key}>
          {(one, at) => (
            <View class="gap-1">
              <View class="flex-row items-center gap-2">
                <View class="min-w-0 flex-1">
                  <AnswerInput label={t("Answer %{number}", { number: at() + 1 })} type={type} options={recordsOf(call, studio.snapshot().collections)} text={one().text} onInput={(text) => set(one().key, { text })} />
                </View>
                <View class="min-w-0 flex-1">
                  <TextInput label={t("Name of answer %{number}", { number: at() + 1 })} value={one().name} placeholder={recordsOf(call, studio.snapshot().collections).find(({ value }) => value === one().text)?.title ?? one().text} onInput={(name) => set(one().key, { name })} />
                </View>
                <View class="w-18 flex-row justify-end">
                  <IconButton size="sm" icon="up" label={t("Make answer %{number} the usual one", { number: at() + 1 })} disabled={at() === 0} onPress={() => first(at())} />
                  <IconButton size="sm" icon="trash" label={t("Remove answer %{number}", { number: at() + 1 })} disabled={rows().length === 1} onPress={() => rows.update((all) => all.filter(({ key }) => key !== one().key))} />
                </View>
              </View>
              <If when={one().text !== "" || type !== "string" ? wrong(at()) : null}>{(problem) => <Text class="text-note text-destructive">{problem()}</Text>}</If>
            </View>
          )}
        </Each>
        <Button size="sm" icon="plus" class="self-start" onPress={() => rows.update((all) => [...all, row(type === "string" ? "" : show(readValue(type, "0") ?? (type === "list" ? [] : false)))])}>
          {t("Another answer")}
        </Button>
      </View>
    </Dialog>
  );
}
