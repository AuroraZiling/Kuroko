import { type JSX, Scroll, signal, Text, untracked, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Json, Snapshot, VariableDecl, VariableType } from "../native/types";
import { usesOf } from "../script/variables";
import type { Studio } from "../studio";
import { Button, Dialog, Field, IconButton, RING, Select, Switch, TextInput } from "../ui";
import { t, told, w } from "../words";

export interface Variable {
  /** As scripts write it. */
  path: string;
  name: string;
  /** Kept across playthroughs. */
  kept: boolean;
  type: VariableType;
  value: Json;
  uses: number;
}

export const TYPES: { value: VariableType; title: string; first: Json }[] = [
  { value: "int", title: w("Whole number"), first: 0 },
  { value: "float", title: w("Number"), first: 0 },
  { value: "bool", title: w("Yes or no"), first: false },
  { value: "string", title: w("Text"), first: "" },
  { value: "list", title: w("List"), first: [] },
];

/** Reads what was typed as a value of `type`; `undefined` when it is none. */
export function readValue(type: VariableType, text: string): Json | undefined {
  const words = text.trim();
  if (type === "string") return text;
  if (type === "bool") return words === "true" ? true : words === "false" ? false : undefined;
  if (type === "int") return /^-?\d+$/.test(words) ? Number(words) : undefined;
  if (type === "float") return words !== "" && Number.isFinite(Number(words)) ? Number(words) : undefined;
  try {
    const list = JSON.parse(words) as Json;
    return Array.isArray(list) ? list : undefined;
  } catch {
    return undefined;
  }
}

export const show = (value: Json) => (typeof value === "string" ? value : JSON.stringify(value));
const NAME = /^[\p{L}_][\p{L}\p{N}_]*(\.[\p{L}_][\p{L}\p{N}_]*)*$/u;

/** Every variable the story counts on: first those of one game. */
export function variablesOf({ manifest, uses }: Snapshot): Variable[] {
  const read = (declared: { [name: string]: VariableDecl }, kept: boolean) =>
    Object.entries(declared).map(([name, { type, default: value }]) => {
      const path = kept ? `persistent.${name}` : name;
      return { path, name, kept, type, value, uses: uses[path]?.length ?? 0 };
    });
  return [...read(manifest.variables, false), ...read(manifest.persistent_variables, true)];
}

/** What is wrong with a text that is no value of its type. */
const notOfType = (type: VariableType) =>
  type === "list" ? t("Not a value of this type: write it as [\"a\", 1].") : t("Not a value of this type.");

export interface ValueInputProps {
  label: string;
  type: VariableType;
  text: string;
  onInput: (text: string) => void;
  onEnter?: () => void;
}

/** A value of a type, as text. */
export function ValueInput(props: ValueInputProps): JSX.Element {
  return (
    <If
      when={props.type === "bool"}
      else={
        <TextInput
          label={props.label}
          mono
          value={props.text}
          invalid={readValue(props.type, props.text) === undefined}
          onInput={props.onInput}
          onEnter={props.onEnter}
        />
      }
    >
      <Select
        label={props.label}
        options={[
          { value: "false", title: t("No") },
          { value: "true", title: t("Yes") },
        ]}
        value={props.text}
        onChange={(next) => next !== null && props.onInput(next)}
      />
    </If>
  );
}

export interface SetValueProps {
  variable: Variable;
  /** What it is now. */
  now: Json;
  /** Where it can be set, the first with Enter. */
  places: readonly { label: string; set: (value: Json) => void }[];
}

/** Gives a variable another value, for trying the story out. */
export function SetValue(props: SetValueProps): JSX.Element {
  const type = untracked(() => props.variable.type);
  const text = signal(untracked(() => show(props.now)));
  const value = () => readValue(type, text());
  const set = (place: SetValueProps["places"][number] | undefined) => {
    const next = value();
    if (next !== undefined) place?.set(next);
  };
  return (
    <View class="w-64 gap-3">
      <Field
        label={t("%{name} from this line on", { name: props.variable.path })}
        problem={value() === undefined ? notOfType(type) : null}
        hint={t("Only for trying it out: no file is changed.")}
      >
        <ValueInput
          label={t("Value of %{name}", { name: props.variable.path })}
          type={type}
          text={text()}
          onInput={text.set}
          onEnter={() => set(props.places[0])}
        />
      </Field>
      <View class="flex-row flex-wrap justify-end gap-2">
        <Each of={[...props.places]} key={({ label }) => label}>
          {(place, index) => (
            <Button size="sm" variant={index() === 0 ? "primary" : "secondary"} disabled={value() === undefined} onPress={() => set(place())}>
              {place().label}
            </Button>
          )}
        </Each>
      </View>
    </View>
  );
}

interface FormProps {
  studio: Studio;
  /** The variable to change, or `null` for a new one. */
  asked: { was: Variable | null } | null;
  taken: string[];
  onClose: () => void;
}

/** Asks what a variable is, and tells where it is used. */
export function VariableForm(props: FormProps): JSX.Element {
  return (
    <Each of={props.asked ? [props.asked] : []} key={(asked) => asked}>
      {(asked) => <Fields {...props} was={asked().was} />}
    </Each>
  );
}

function Fields(props: FormProps & { was: Variable | null }): JSX.Element {
  const { studio, was } = props;
  const name = signal(was?.name ?? "");
  const type = signal<VariableType>(was?.type ?? "int");
  const text = signal(was ? show(was.value) : "0");
  const kept = signal(was?.kept ?? false);
  const uses = was ? usesOf(studio, was.path) : [];

  const path = () => (kept() ? `persistent.${name().trim()}` : name().trim());
  const problem = () => {
    if (name().trim() === "") return null;
    if (!NAME.test(name().trim())) return t("Letters, digits and _ only, with dots between parts.");
    if (path() !== was?.path && props.taken.includes(path())) return t("There is one of this name already.");
    return null;
  };
  const value = () => readValue(type(), text());
  const change = (next: string | null) => {
    if (next === null) return;
    type.set(next as VariableType);
    if (readValue(next as VariableType, text()) === undefined) text.set(show(TYPES.find((known) => known.value === next)!.first));
  };
  const place = (variable: { kept: boolean; name: string }) => [
    variable.kept ? "persistent_variables" : "variables",
    variable.name,
  ];
  const save = () => {
    const declared = { type: type(), default: value()! };
    const now = { kept: kept(), name: name().trim() };
    if (!studio.setManifest(place(now), declared)) return;
    if (was && was.path !== path()) studio.setManifest(place(was), null);
    props.onClose();
  };
  const remove = () => {
    if (was) studio.setManifest(place(was), null);
    props.onClose();
  };

  return (
    <Dialog
      open
      title={was ? was.path : t("New variable")}
      action={was ? t("Save") : t("Create")}
      disabled={name().trim() === "" || problem() !== null || value() === undefined}
      onClose={props.onClose}
      onConfirm={save}
    >
      <View class="gap-4">
        <Field label={t("Name")} problem={problem()} hint={was && was.uses > 0 && path() !== was.path ? t("The new name is not written into the scenes that use it.") : undefined}>
          <TextInput label={t("Name")} autoFocus={!was} mono value={name()} placeholder="affection.rin" onInput={name.set} />
        </Field>
        <Field label={t("Type")}>
          <Select label={t("Type")} options={told(TYPES)} value={type()} onChange={change} />
        </Field>
        <Field label={t("Starts as")} problem={value() === undefined ? notOfType(type()) : null}>
          <ValueInput label={t("Starts as")} type={type()} text={text()} onInput={text.set} />
        </Field>
        <Switch
          label={t("Lasts across games")}
          hint={t("Scripts write it as persistent.%{name}.", { name: name().trim() || t("name") })}
          checked={kept()}
          onChange={kept.set}
        />
        <If when={uses.length > 0}>
          <View class="gap-1">
            <Text class="text-note font-medium text-muted-foreground">{t("Where it is used")}</Text>
            <Scroll class="-mx-1 max-h-44">
              <View class="px-1 py-0.5">
                <Each of={uses} key={({ file, line }) => `${file}:${line}`}>
                  {(use) => (
                    <Base
                      accessibilityLabel={t("%{scene}, line %{line}: %{words}", { scene: use().scene, line: use().line + 1, words: use().words })}
                      onPress={() => {
                        props.onClose();
                        studio.go(use().file, { line: use().line, column: 0 });
                      }}
                      class={`h-8 flex-row items-center gap-3 rounded-(--radius-control) px-2 hover:bg-hover active:bg-press ${RING}`}
                    >
                      <Text class="min-w-0 flex-1 truncate text-note text-foreground">{use().words}</Text>
                      <Text class="max-w-32 shrink-0 truncate text-note text-faint">{use().scene}</Text>
                    </Base>
                  )}
                </Each>
              </View>
            </Scroll>
          </View>
        </If>
        <If when={was}>
          <View class="flex-row">
            <IconButton icon="trash" variant="danger" label={t("Remove this variable")} onPress={remove} />
          </View>
        </If>
      </View>
    </Dialog>
  );
}
