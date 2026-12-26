import { type JSX, signal, Text, View } from "nsh";

import type { Json, OwnCall } from "../native/types";
import type { Studio } from "../studio";
import { Button, Dialog, Field, IconButton, type Option, Select } from "../ui";
import { t, tn } from "../words";
import { readValue, show } from "../world/VariableForm";
import { AnswerInput } from "./AnswerInput";
import { addWay, answerTitle, leadTo, NEW_PART, recordsOf, removeWay, sameValue, setAnswer, type Way, waysOf } from "./ways";
import { conditionWords } from "./conditions";
import type { Passage } from "./passage";
import { labelOptions } from "./variables";

export interface BranchesProps {
  studio: Studio;
  at: Passage;
  call: OwnCall;
}

/** What the call can answer, and the records it can answer with, as far as nothing leads anywhere for them yet. */
function options({ studio, call }: BranchesProps, taken: readonly Json[]): Option[] {
  const known = call.results.map(({ value }) => ({ value: show(value), title: answerTitle(call, value, studio.snapshot().collections), group: t("It can answer") }));
  const records = recordsOf(call, studio.snapshot().collections).filter(({ value }) => !known.some((one) => one.value === value));
  const all = [...known, ...records.map((record) => ({ ...record, group: t("In its content") }))];
  return all.filter(({ value }) => !taken.some((one) => show(one) === value));
}

/** Writes about an answer. One that nobody has declared yet is declared with it, in one change. */
function withAnswer({ studio, call }: BranchesProps, value: Json, write: () => boolean): boolean {
  if (call.results.some((result) => sameValue(result.value, value))) return write();
  const answers = [...call.results, { value, name: null }];
  return studio.together(t("Nothing was written"), (project) => project.setAnswers(call.target, answers as unknown as Json), write);
}

/** Where the story goes with each answer of a call: the conditions below it in the script, as a table. */
export function Branches(props: BranchesProps): JSX.Element {
  const { studio } = props;
  const type = () => props.call.returns!;
  const now = () => waysOf(studio, props.at);
  const adding = signal(false);
  const taken = () => (now()?.ways ?? []).flatMap(({ value }) => (value === undefined ? [] : [value]));
  const remove = (way: Way) => {
    const name = way.value === undefined ? conditionWords(way.condition!) : answerTitle(props.call, way.value, studio.snapshot().collections);
    if (way.lines === 0) return void removeWay(studio, props.at, way);
    studio.question.set({
      title: t("Remove what happens with %{answer}?", { answer: name }),
      message: tn(way.lines, "The line that is only for it goes too.", "%{count} lines that are only for it go too."),
      action: t("Remove"),
      cancel: t("Cancel"),
      mine: () => void removeWay(studio, props.at, way),
    });
  };
  return (
    <If when={now()}>
      {(ways) => (
        <View role="group" accessibilityLabel={t("Where each answer leads")} class="gap-2.5 border-t border-border pt-3">
          <Text class="text-note font-medium text-muted-foreground">{t("Where each answer leads")}</Text>
          <Each of={ways().ways} key={({ at, value }) => `${at} ${value === undefined}`}>
            {(way) => {
              const name = () => (way().value === undefined ? conditionWords(way().condition!) : answerTitle(props.call, way().value!, studio.snapshot().collections));
              const again = (text: string) => {
                const value = readValue(type(), text);
                if (value === undefined || value === "" || sameValue(value, way().value!)) return;
                withAnswer(props, value, () => setAnswer(studio, props.at, way(), value));
              };
              return (
                <View class="gap-1">
                  <View class="flex-row items-center gap-1.5">
                    <View class="min-w-0 flex-1">
                      <If
                        when={way().value !== undefined}
                        else={
                          <Button size="sm" variant="ghost" icon="scene" hint={t("This asks for more than one answer. It is written in the script.")} onPress={() => studio.go(props.at.file, { line: way().line, column: 0 })}>
                            {name()}
                          </Button>
                        }
                      >
                        <AnswerInput
                          label={t("Answer %{number}", { number: way().at + 1 })}
                          type={type()}
                          options={[{ value: show(way().value!), title: name() }, ...options(props, taken())]}
                          text={show(way().value!)}
                          onInput={again}
                        />
                      </If>
                    </View>
                    <Goes {...props} label={t("Where %{answer} leads", { answer: name() })} way={way()} onGo={(to) => leadTo(studio, props.at, way(), { to, title: name() })} />
                    <IconButton size="sm" icon="close" label={t("Remove what happens with %{answer}", { answer: name() })} onPress={() => remove(way())} />
                  </View>
                  <Own way={way()} />
                </View>
              );
            }}
          </Each>
          <If when={ways().ways.length > 0}>
            <View class="gap-1">
              <View class="flex-row items-center gap-1.5">
                <View class="min-w-0 flex-1">
                  <Text class="px-2.5 text-body text-muted-foreground">{t("Any other answer")}</Text>
                </View>
                <Goes
                  {...props}
                  label={t("Where any other answer leads")}
                  way={ways().otherwise}
                  onGo={(to) => leadTo(studio, props.at, ways().otherwise, { to, title: t("Any other answer") })}
                />
                <View class="w-7" />
              </View>
              <Own way={ways().otherwise} />
            </View>
          </If>
          <If when={ways().ways.length === 0}>
            <Text class="text-note text-pretty text-faint">{t("The story goes on below, whatever comes back.")}</Text>
          </If>
          <Button size="sm" icon="plus" class="self-start" onPress={() => adding.set(true)}>{t("Add an answer…")}</Button>
          <If when={adding()}>
            <NewWay {...props} taken={taken()} onClose={() => adding.set(false)} />
          </If>
        </View>
      )}
    </If>
  );
}

/** What a way has besides where it leads. */
function Own(props: { way: Way | null }): JSX.Element {
  return (
    <If when={props.way?.lines}>
      {(lines) => <Text class="px-2.5 text-note text-faint">{tn(lines(), "after 1 line of its own", "after %{count} lines of its own")}</Text>}
    </If>
  );
}

/** The places a way can lead to. */
const places = ({ studio, at }: BranchesProps): Option[] => [{ value: NEW_PART, title: t("A new part") }, ...labelOptions(studio.snapshot(), at.file)];

function Goes(props: BranchesProps & { label: string; way: Way | null; onGo: (to: string | null) => void }): JSX.Element {
  return (
    <Select class="min-w-0 flex-1" label={props.label} clearable searchable placeholder={t("What comes below")} options={places(props)} value={props.way?.to ?? null} onChange={props.onGo} />
  );
}

/** Asks for one more answer and where it leads. */
function NewWay(props: BranchesProps & { taken: readonly Json[]; onClose: () => void }): JSX.Element {
  const { studio } = props;
  const type = props.call.returns!;
  const known = () => options(props, props.taken);
  const text = signal(known()[0]?.value ?? "");
  const to = signal<string | null>(NEW_PART);
  const value = () => readValue(type, text());
  const problem = () => {
    const now = value();
    if (now === undefined) return t("Not a value of this type.");
    return props.taken.some((one) => sameValue(one, now)) ? t("It leads somewhere already.") : null;
  };
  const isNew = () => value() !== undefined && !props.call.results.some((result) => sameValue(result.value, value()!));
  const title = () => answerTitle(props.call, value()!, studio.snapshot().collections);
  const add = () => {
    const now = value()!;
    if (withAnswer(props, now, () => addWay(studio, props.at, now, { to: to(), title: title() }))) props.onClose();
  };
  return (
    <Dialog
      open
      title={t("Add an answer")}
      message={t("It is written below the call as a condition. Any other answer goes on as before.")}
      action={t("Add")}
      disabled={problem() !== null || text().trim() === ""}
      onClose={props.onClose}
      onConfirm={add}
    >
      <View class="gap-3">
        <Field layout="row" label={t("Answer")} problem={text() === "" ? null : problem()} hint={isNew() && text() !== "" ? t("It is new: the stage and playtests try it from now on.") : undefined}>
          <AnswerInput label={t("Answer")} type={type} options={known()} text={text()} onInput={text.set} />
        </Field>
        <Field layout="row" label={t("Leads to")}>
          <Select label={t("Leads to")} clearable searchable placeholder={t("What comes below")} options={places(props)} value={to()} onChange={to.set} />
        </Field>
      </View>
    </Dialog>
  );
}
