import { type JSX, signal, Text, View } from "nsh";

import type { Condition, Test } from "../native/types";
import type { Studio } from "../studio";
import { Button, complain, Icon, IconButton, NumberInput, Select, Suggest, TextInput } from "../ui";
import { t } from "../words";
import { COMPARED, expressionProblem, firstTest, numberOf, readCondition, testOf, typeOf, unquoted, writeCondition } from "./conditions";
import { variableOptions } from "./variables";

export interface ConditionInputProps {
  studio: Studio;
  label: string;
  /** The condition as the script writes it; empty for none. */
  value: string;
  /** What it is called to have none; without it there has to be one. */
  none?: string;
  onChange: (value: string | null) => void;
}

/** A condition, comparison by comparison. One that is more than a list of them is text. */
export function ConditionInput(props: ConditionInputProps): JSX.Element {
  const { studio } = props;
  const typed = signal(false);
  const condition = (): Condition | null => (props.value === "" ? null : readCondition(props.value));
  const write = (next: Condition) => {
    try {
      props.onChange(writeCondition(next));
    } catch (error) {
      complain(t("That is no condition"), error);
    }
  };
  const tests = () => condition()?.tests ?? [];
  const put = (index: number, test: Test) =>
    write({ ...condition()!, tests: tests().map((other, at) => (at === index ? test : other)) });
  const drop = (index: number) => {
    const left = tests().filter((_, at) => at !== index);
    if (left.length === 0) props.onChange(null);
    else write({ ...condition()!, tests: left });
  };
  const add = () => {
    const test = firstTest(studio.snapshot());
    if (test === null) return typed.set(true);
    write({ any: condition()?.any ?? false, tests: [...tests(), test] });
  };
  const asText = () => typed() || (props.value !== "" && condition() === null);
  return (
    <View class="gap-1.5" role="group" accessibilityLabel={props.label}>
      <If
        when={asText()}
        else={
          <>
            <Each of={tests()} key={(_, index) => index}>
              {(test, index) => (
                <View class="gap-1.5">
                  <If when={index() > 0}>
                    <Select
                      variant="plain"
                      class="self-start"
                      label={t("How they go together")}
                      options={[
                        { value: "and", title: t("and") },
                        { value: "or", title: t("or") },
                      ]}
                      value={condition()?.any ? "or" : "and"}
                      onChange={(join) => write({ any: join === "or", tests: tests() })}
                    />
                  </If>
                  <TestInput
                    studio={studio}
                    test={test()}
                    onChange={(next) => put(index(), next)}
                    onRemove={props.none !== undefined || tests().length > 1 ? () => drop(index()) : undefined}
                  />
                </View>
              )}
            </Each>
            <View class={`flex-row flex-wrap items-center gap-1.5 ${tests().length === 0 ? "min-h-9" : ""}`}>
              <If when={tests().length === 0}>
                <Text class="grow whitespace-nowrap text-body text-faint">{props.none}</Text>
              </If>
              <Button size="sm" icon="plus" onPress={add}>
                {tests().length === 0 ? t("Add a condition") : t("Add another")}
              </Button>
              <If when={tests().length > 0}>
                <Button size="sm" variant="ghost" onPress={() => typed.set(true)}>
                  {t("As text")}
                </Button>
              </If>
            </View>
          </>
        }
      >
        <TextInput
          label={props.label}
          mono
          placeholder={props.none}
          value={props.value}
          invalid={props.value !== "" && expressionProblem(props.value) !== null}
          onChange={(value) => (value.trim() !== "" || props.none !== undefined) && props.onChange(value.trim() || null)}
        />
        <If when={props.value !== "" && expressionProblem(props.value)}>
          {(problem) => <Text class="text-note text-destructive">{problem()}</Text>}
        </If>
        <If when={props.value === "" || condition() !== null}>
          <Button size="sm" variant="ghost" class="self-start" onPress={() => typed.set(false)}>
            {t("Step by step")}
          </Button>
        </If>
      </If>
      <If when={props.value !== "" && expressionProblem(props.value) === null}>
        <Truth holds={studio.holds(props.value)} />
      </If>
    </View>
  );
}

/** Whether a condition holds, as the game would have it. What cannot be told is said to be that, and not to be false. */
export function Truth(props: { holds: boolean | null }): JSX.Element {
  const words = () => (props.holds === null ? t("Cannot be told at this line") : props.holds ? t("Holds at this line") : t("Does not hold at this line"));
  return (
    <View class="flex-row items-center gap-1.5">
      <Icon name={props.holds === null ? "info" : props.holds ? "check" : "close"} size="xs" class={props.holds ? "tint-success" : "tint-faint"} />
      <Text class="text-note text-muted-foreground">{words()}</Text>
    </View>
  );
}

const NUMBERS: Test["op"][] = [">=", ">", "==", "!=", "<=", "<"];
const compared = (ops: readonly Test["op"][]) => ops.map((op) => ({ value: op, title: t(COMPARED[op]) }));

interface TestInputProps {
  studio: Studio;
  test: Test;
  onChange: (test: Test) => void;
  onRemove?: () => void;
}

/** One comparison, with what fits the variable. */
function TestInput(props: TestInputProps): JSX.Element {
  const { studio } = props;
  const type = () => typeOf(studio.snapshot(), props.test.variable);
  const yes = () => type() === "bool" && (props.test.value === "true" || props.test.value === "false");
  const number = () => (type() === "int" || type() === "float" ? numberOf(props.test.value) : null);
  const words = () => (type() === "string" ? unquoted(props.test.value) : null);
  const set = (change: Partial<Test>) => props.onChange({ ...props.test, ...change });
  return (
    <View class="gap-1.5 rounded-(--radius-control) border border-border bg-card p-2">
      <View class="flex-row items-center gap-1">
        <Suggest
          class="flex-1"
          label={t("Variable")}
          options={variableOptions(studio.snapshot())}
          value={props.test.variable}
          onChange={(variable) => props.onChange(testOf(studio.snapshot(), variable.trim()))}
        />
        <If when={props.onRemove}>
          {(remove) => <IconButton size="sm" icon="close" label={t("Take this away")} onPress={() => remove()()} />}
        </If>
      </View>
      <View class="flex-row gap-1.5">
        <If
          when={yes()}
          else={
            <Select
              class="flex-1"
              label={t("Compared")}
              options={compared(type() === "string" ? ["==", "!="] : NUMBERS)}
              value={props.test.op}
              onChange={(op) => op !== null && set({ op: op as Test["op"] })}
            />
          }
        >
          <Select
            class="flex-1"
            label={t("It is")}
            options={[
              { value: "true", title: t("is yes") },
              { value: "false", title: t("is no") },
            ]}
            value={(props.test.value === "true") === (props.test.op === "==") ? "true" : "false"}
            onChange={(value) => value !== null && set({ op: "==", value })}
          />
        </If>
        <If when={number() !== null}>
          <NumberInput
            class="flex-1"
            label={t("Value")}
            step={1}
            value={number()}
            onChange={(value) => value !== null && set({ value: String(value) })}
          />
        </If>
        <If when={words() !== null}>
          <TextInput class="flex-1" label={t("Value")} value={words()!} onChange={(value) => set({ value: JSON.stringify(value) })} />
        </If>
        <If when={!yes() && number() === null && words() === null}>
          <TextInput
            class="flex-1"
            label={t("Value")}
            mono
            value={props.test.value}
            onChange={(value) => value.trim() !== "" && set({ value: value.trim() })}
          />
        </If>
      </View>
    </View>
  );
}
