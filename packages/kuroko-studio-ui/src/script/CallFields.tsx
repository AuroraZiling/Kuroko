import { type Accessor, type JSX, signal, Text, View } from "nsh";

import { StudioScript } from "kuroko/studio";

import type { Card, Field as CardField, OwnCall } from "../native/types";
import type { Studio } from "../studio";
import { Field, IconButton, Suggest, TextInput } from "../ui";
import { listed } from "../wording";
import { t } from "../words";
import { AskedField, ofArgument } from "./Asked";
import { type Asked, askedOfArg, callNamed, fitting } from "./asking";
import { typeOf } from "./conditions";
import { fieldTitle } from "./directives";
import { Folded } from "./Folded";
import { NewVariable } from "./NewVariable";
import { labelOptions } from "./variables";

const ARGUMENT = "arg:";

export interface CallFieldsProps {
  studio: Studio;
  card: Accessor<Card>;
  /** What the game declares for it. */
  call: Accessor<OwnCall | null>;
  onChange: (...changes: [key: string, value: string | null][]) => void;
}

/** A `@call` of one of the game's screens, with a control for each value that the screen asks for. */
export function CallFields(props: CallFieldsProps): JSX.Element {
  const { studio, card } = props;
  const { snapshot } = studio;
  const written = (key: string): CardField | null => card().fields.find((field) => field.key === key) ?? null;
  const asked = () => (props.call()?.args ?? []).map(askedOfArg);
  const common = () => asked().filter(({ advanced }) => !advanced);
  const more = () => asked().filter(({ advanced }) => advanced);
  /** What the script gives and the screen knows nothing of. */
  const unknown = () =>
    card().fields.filter(({ kind, key }) => kind === "arg" && !asked().some(({ name }) => key === `${ARGUMENT}${name}`));
  const given = () => listed(more().filter(({ name }) => written(`${ARGUMENT}${name}`) !== null).map(({ title }) => title)) || t("As usual");
  const field = (one: Accessor<Asked>) => {
    const key = `${ARGUMENT}${one().name}`;
    return <AskedField studio={studio} asked={one()} given={ofArgument(() => written(key), (text) => props.onChange([key, text]))} />;
  };
  // What is declared anew has another control.
  const keyOf = (one: Asked) => `${props.call()?.target} ${JSON.stringify(one)}`;
  const target = () => written("target")?.value ?? "";
  const bind = () => written("bind")?.value ?? null;
  /** The name of the variable that is to be made. */
  const making = signal<string | null>(null);
  /** A name that the game does not know yet is made one first. */
  const keep = (variable: string) => {
    if (variable === "") return;
    if (props.call()?.returns && typeOf(snapshot(), variable) === null) return making.set(variable);
    props.onChange(["bind", variable]);
  };
  const screens = () => [
    ...snapshot().calls.map(({ target, name }) => ({ value: target, title: name ?? target, group: t("The game's own screens") })),
    ...labelOptions(snapshot(), studio.scene()),
  ];
  /** Another screen takes only what it knows by the same name. */
  const lead = (to: string) => {
    const taken = callNamed(to)?.args.map(({ name }) => `${ARGUMENT}${name}`) ?? [];
    const lost = card().fields.filter(({ kind, key }) => kind === "arg" && !taken.includes(key));
    props.onChange(...lost.map(({ key }): [string, null] => [key, null]), ["target", to]);
  };
  return (
    <>
      <If when={props.call()?.description}>{(about) => <Text class="text-note text-pretty text-muted-foreground">{about()}</Text>}</If>
      <Each of={common()} key={keyOf}>
        {field}
      </Each>
      <Each of={unknown()} key={({ key }) => key}>
        {(extra) => {
          const name = extra().key.slice(ARGUMENT.length);
          const problem = () => StudioScript.expressionProblem(extra().value ?? "") ?? t("Nothing of this name is asked for");
          return (
            <Field layout="row" label={name} problem={problem()}>
              <View class="flex-row items-center gap-1">
                <TextInput class="flex-1" label={name} mono value={extra().value ?? ""} onChange={(next) => next.trim() !== "" && props.onChange([extra().key, next.trim()])} />
                <IconButton size="sm" icon="close" label={t("Leave out %{name}", { name })} onPress={() => props.onChange([extra().key, null])} />
              </View>
            </Field>
          );
        }}
      </Each>
      <If when={props.call()?.returns !== null || bind() !== null}>
        <Field layout="row" label={fieldTitle({ key: "bind", kind: "variable", required: false })}>
          <View class="flex-row items-center gap-1">
            <Suggest
              class="flex-1"
              label={fieldTitle({ key: "bind", kind: "variable", required: false })}
              options={fitting(snapshot(), props.call()?.returns ?? null)}
              value={bind() ?? ""}
              placeholder={t("Nowhere")}
              onChange={(variable) => keep(variable.trim())}
            />
            <If when={props.call()?.returns}>
              <IconButton size="sm" icon="plus" label={t("New variable for the result")} onPress={() => making.set("")} />
            </If>
            <If when={bind() !== null}>
              <IconButton size="sm" icon="close" label={t("Keep the result nowhere")} onPress={() => props.onChange(["bind", null])} />
            </If>
          </View>
        </Field>
        <Each of={making() === null ? [] : [making()!]} key={(name) => name}>
          {(name) => (
            <NewVariable studio={studio} type={props.call()!.returns!} name={name()} onClose={() => making.set(null)} write={(variable) => props.onChange(["bind", variable])} />
          )}
        </Each>
      </If>
      <Folded id={`call:${target()}`} title={t("More")} says={given()}>
        <Each of={more()} key={keyOf}>
          {field}
        </Each>
        <Field layout="row" label={t("Leads to")} hint={t("Declared in %{file}", { file: props.call()?.declared ?? "" })}>
          <Suggest label={t("Leads to")} options={screens()} value={target()} onChange={lead} />
        </Field>
      </Folded>
    </>
  );
}
