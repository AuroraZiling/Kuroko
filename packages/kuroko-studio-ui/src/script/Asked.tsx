// A value that a game asks for in its own words: an argument of one of its screens, a parameter of a directive it brings,
// or what the HUD reads. All of them have the same controls.

import { type Accessor, type JSX, signal, View } from "nsh";

import { follow } from "kuroko-player-ui";

import { colorsOf } from "../look/colors";
import { literal } from "../native/script";
import type { Field as CardField, Json } from "../native/types";
import type { Studio } from "../studio";
import { Button, ColorInput, type Command, Field, MoreButton, NumberInput, type Option, Select, Several, Slider, Suggest, Switch, TextInput } from "../ui";
import { t } from "../words";
import { AssetSelect } from "./AssetSelect";
import { expressionProblem } from "./conditions";
import { Listed } from "./Listed";
import { RecordSelect } from "./RecordSelect";
import { type Asked, fitting, startOf } from "./asking";
import { labelOptions, variableOptions } from "./variables";

/** How a value is written: as itself, as the variable that has it, or as something that is worked out. */
type Way = "value" | "variable" | "expression";

/** What the script has of a value, and what can be made of it. Nothing is written but what is chosen here. */
export interface Given {
  /** As it is written; `null` where it is left out. */
  text: () => string | null;
  /** The plain value; `null` where it is none. */
  value: () => Json | null;
  /** The variable that is written in its place. */
  variable: () => string | null;
  /** Whether it can be more than a plain value. */
  open: boolean;
  put: (value: Json) => void;
  write: (text: string | null) => void;
}

/** An argument of a call. */
export function ofArgument(field: Accessor<CardField | null>, write: (text: string | null) => void): Given {
  const arg = () => {
    const now = field();
    return now?.kind === "arg" ? now : null;
  };
  return {
    text: () => arg()?.value ?? null,
    value: () => arg()?.literal ?? null,
    variable: () => arg()?.variable ?? null,
    open: true,
    put: (value) => write(literal(value)),
    write,
  };
}

/** A parameter of a directive that the game brings: text, whatever it is for. */
export function ofParameter(field: Accessor<CardField>, write: (text: string | null) => void): Given {
  return {
    text: () => field().value,
    value: () => field().value,
    variable: () => null,
    open: false,
    put: (value) => write(String(value)),
    write,
  };
}

const NUMBERS = ["number", "slider"];
const tidy = (value: number) => Math.round(value * 1e6) / 1e6;

/** What a control can show of a value; `null` for what it cannot. */
function shown(asked: Asked, value: Json | null): Json | null {
  if (value === null) return null;
  if (NUMBERS.includes(asked.control)) {
    const number = typeof value === "string" && asked.type === null && value.trim() !== "" ? Number(value) : value;
    if (typeof number !== "number" || !Number.isFinite(number)) return null;
    // What is beyond its ends would be moved there.
    const outside = asked.control === "slider" && (number < asked.min! || number > asked.max!);
    return outside ? null : number;
  }
  switch (asked.control) {
    case "switch":
      if (asked.type === null && (value === "true" || value === "false")) return value === "true";
      return typeof value === "boolean" ? value : null;
    case "select":
      return typeof value === "object" ? null : value;
    case "multi-select":
      return Array.isArray(value) && value.every((one) => asked.options.some((option) => same(option.value, one))) ? value : null;
    case "list":
      return Array.isArray(value) && value.every((one) => typeof one === "string" && !one.includes("\n")) ? value : null;
    case "items":
      return Array.isArray(value) && value.every((one) => typeof one === "string") ? value : null;
    case "color":
      return typeof value === "string" && value.startsWith("#") ? value : null;
    default:
      return typeof value === "string" ? value : null;
  }
}

const same = (a: Json, b: Json) => (typeof a === typeof b ? a === b : String(a) === String(b));

export interface AskedFieldProps {
  studio: Studio;
  asked: Asked;
  given: Given;
}

/** A value with its name, its control, and the way it is written. */
export function AskedField(props: AskedFieldProps): JSX.Element {
  const { studio, asked, given } = props;
  /** Another way that was chosen, until something is written in it. */
  const chosen = signal<Way | null>(null);
  follow(given.text, () => chosen.set(null));
  const written = (): Way => {
    if (given.text() === null) return asked.control === "variable" && given.open ? "variable" : "value";
    if (given.variable() !== null) return "variable";
    return asked.control === "variable" ? "expression" : shown(asked, given.value()) === null ? "expression" : "value";
  };
  const way = () => chosen() ?? written();
  const label = asked.title;
  const ways = (): (Command | null)[] => [
    ...(given.open
      ? [
          ...(asked.control === "variable" ? [] : [{ label: t("A fixed value"), checked: way() === "value", run: () => chosen.set("value") }]),
          { label: t("What a variable holds"), checked: way() === "variable", run: () => chosen.set("variable") },
          { label: t("Worked out from others"), checked: way() === "expression", run: () => chosen.set("expression") },
        ]
      : []),
    ...(given.open && !asked.required ? [null] : []),
    ...(asked.required ? [] : [{ label: t("Do not give it"), disabled: given.text() === null, run: () => given.write(null) }]),
  ];
  const problem = () => {
    if (given.text() === null) return asked.required ? t("This has to be given") : null;
    return given.open && way() === "expression" ? expressionProblem(given.text()!) : null;
  };
  const hint = () => {
    const usual = asked.usual === null ? t("Not given") : t("%{usual}, as usual", { usual: asked.usual });
    return [asked.help, given.text() === null && !asked.required && !SAYS.includes(asked.control) ? usual : null].filter(Boolean).join(" · ") || undefined;
  };
  return (
    <Field layout="row" label={label} hint={hint()} problem={problem()}>
      <View class="flex-row items-start gap-1">
        <View class="min-w-0 flex-1">
          <If when={way() === "value"}>
            <Plain studio={studio} asked={asked} given={given} />
          </If>
          <If when={way() === "variable"}>
            <Suggest
              label={t("%{label}, a variable", { label })}
              options={fitting(studio.snapshot(), asked.type)}
              value={given.variable() ?? ""}
              placeholder={t("Choose a variable")}
              onChange={(variable) => given.write(variable.trim())}
            />
          </If>
          <If when={way() === "expression"}>
            <TextInput
              label={given.open ? t("%{label}, worked out", { label }) : label}
              mono
              value={given.text() ?? ""}
              onChange={(next) => (next.trim() !== "" || !asked.required) && given.write(next.trim() || null)}
            />
          </If>
        </View>
        <If when={ways().length > 0}>
          <View class="h-9 justify-center">
            <MoreButton label={t("How %{label} is given", { label })} commands={ways()} />
          </View>
        </If>
      </View>
    </Field>
  );
}

/** These say in themselves that they are empty. */
const SAYS: readonly string[] = ["text", "multiline", "number", "select", "list", "items", "variable", "character", "record"];
/** As a lamp has it, for a color that is chosen for the first time. */
const A_COLOR = "#ffd9b0";

/** A plain value in the control that fits it. */
export function Plain(props: AskedFieldProps): JSX.Element {
  const { studio, asked, given } = props;
  const { snapshot } = studio;
  const label = asked.title;
  const now = () => shown(asked, given.value());
  const text = () => (typeof now() === "string" ? (now() as string) : "");
  const usual = asked.usual === null ? (asked.required ? undefined : t("Not given")) : t("%{usual}, as usual", { usual: asked.usual });
  /** What was emptied is left out, where it can be. */
  const say = (next: string) => {
    if (next === "" && (!asked.required || !given.open)) return asked.required ? undefined : given.write(null);
    given.put(next);
  };
  const choose = (next: string | null) => (next === null || next === "" ? !asked.required && given.write(null) : given.put(next));

  switch (asked.control) {
    case "slider":
      return (
        <Slider
          label={label}
          min={asked.min!}
          max={asked.max!}
          step={asked.step ?? (asked.type === "int" ? 1 : (asked.max! - asked.min!) / 100)}
          format={(value) => (now() === null && asked.usual === null ? "–" : String(tidy(value)))}
          value={(now() as number | null) ?? (Number(asked.usual) || asked.min!)}
          onChange={(value) => (given.text() !== null || String(tidy(value)) !== asked.usual) && given.put(tidy(value))}
        />
      );
    case "number":
      return (
        <NumberInput
          label={label}
          min={asked.min ?? undefined}
          max={asked.max ?? undefined}
          step={asked.step ?? (asked.type === "float" ? 0.1 : 1)}
          placeholder={usual}
          value={now() as number | null}
          onChange={(value) => {
            if (value !== null) given.put(asked.type === "int" ? Math.round(value) : tidy(value));
            else if (!asked.required) given.write(null);
          }}
        />
      );
    case "switch":
      return <Switch label={label} bare checked={(now() ?? asked.usual === "true") === true} onChange={(on) => given.put(on)} />;
    case "select": {
      const key = (value: Json) => JSON.stringify(value);
      const options = () => asked.options.map(({ value, title }) => ({ value: key(value), title }));
      const value = () => {
        const written = now();
        if (written === null) return null;
        const known = asked.options.find((option) => same(option.value, written));
        return known === undefined ? String(written) : key(known.value);
      };
      return (
        <Select
          label={label}
          clearable={!asked.required}
          searchable={asked.options.length > 12}
          options={options()}
          value={value()}
          placeholder={usual}
          onChange={(next) => (next === null ? !asked.required && given.write(null) : given.put(JSON.parse(next) as Json))}
        />
      );
    }
    case "multi-select": {
      const key = (value: Json) => JSON.stringify(value);
      return (
        <Several
          label={label}
          options={asked.options.map(({ value, title }) => ({ value: key(value), title }))}
          values={((now() as Json[] | null) ?? []).map((value) => key(asked.options.find((option) => same(option.value, value))!.value))}
          onChange={(values) => given.put(values.map((value) => JSON.parse(value) as Json))}
        />
      );
    }
    case "list":
      return (
        <TextInput
          label={label}
          rows={2}
          placeholder={t("One in each line")}
          value={((now() as string[] | null) ?? []).join("\n")}
          onChange={(next) => {
            const lines = next.split("\n").map((line) => line.trim()).filter(Boolean);
            if (lines.length === 0 && !asked.required) given.write(null);
            else given.put(lines);
          }}
        />
      );
    case "color":
      return (
        <If when={text() !== ""} else={<Button class="self-start" onPress={() => given.put(A_COLOR)}>{t("Choose a color")}</Button>}>
          <ColorInput label={label} swatches={colorsOf(snapshot())} value={text()} onChange={(color) => given.put(color)} />
        </If>
      );
    case "image":
    case "audio":
      return <AssetSelect studio={studio} label={label} kind={asked.kind!} value={text() || null} placeholder={usual} onChange={choose} />;
    case "character":
      return (
        <Select
          label={label}
          clearable={!asked.required}
          options={snapshot().characters.map(({ id, name }) => ({ value: id, title: name }))}
          value={snapshot().characters.find(({ id, name, aliases }) => [id, name, ...aliases].includes(text()))?.id ?? (text() || null)}
          placeholder={usual ?? t("Nobody")}
          onChange={choose}
        />
      );
    case "record":
      return (
        <RecordSelect
          studio={studio}
          label={label}
          collection={asked.collection!}
          value={text() || null}
          required={asked.required}
          placeholder={usual}
          onChange={choose}
        />
      );
    case "items":
      return (
        <Listed
          label={label}
          values={(now() as string[] | null) ?? []}
          empty={t("Nothing chosen")}
          onAdd={() => startOf(snapshot(), studio.scene(), asked.item!) as string}
          onChange={(values) => (values.length === 0 && !asked.required ? given.write(null) : given.put(values))}
        >
          {(value, put, title) => (
            <Plain
              studio={studio}
              asked={{ ...asked.item!, title }}
              given={{ text: value, value, variable: () => null, open: false, put: (next) => put(String(next)), write: (next) => next !== null && put(next) }}
            />
          )}
        </Listed>
      );
    case "label":
      return <Suggest label={label} options={labelOptions(snapshot(), studio.scene())} value={text()} placeholder={usual} onChange={choose} />;
    case "variable":
      return <Suggest label={label} options={variableOptions(snapshot())} value={text()} placeholder={usual} onChange={choose} />;
    case "multiline":
      return <TextInput label={label} rows={3} value={text()} placeholder={usual} onChange={say} />;
    default:
      return <TextInput label={label} value={text()} placeholder={usual} onChange={say} />;
  }
}

/** What a value that only shows reads: a variable, or something worked out of some. It never changes them. */
export function Reading(props: { studio: Studio; label: string; value: string; onChange: (expression: string) => void }): JSX.Element {
  const { studio } = props;
  const known = () => variableOptions(studio.snapshot());
  const calculated = signal(false);
  follow(() => props.value, () => calculated.set(false));
  const plain = () => /^[\p{L}_][\p{L}\p{N}_.]*$/u.test(props.value.trim());
  const way = (): Way => (calculated() || !plain() ? "expression" : "variable");
  return (
    <View class="min-w-0 flex-1 flex-row items-center gap-1">
        <If
          when={way() === "variable"}
          else={<TextInput class="flex-1" label={props.label} mono value={props.value} invalid={expressionProblem(props.value) !== null} onChange={(next) => next.trim() !== "" && props.onChange(next.trim())} />}
        >
          <Suggest class="flex-1" label={props.label} options={known()} value={props.value} onChange={(next) => next.trim() !== "" && props.onChange(next.trim())} />
        </If>
        <MoreButton
          label={t("How %{label} is given", { label: props.label })}
          commands={[
            { label: t("What a variable holds"), checked: way() === "variable", disabled: known().length === 0, run: () => (plain() ? calculated.set(false) : props.onChange(known()[0]!.value)) },
            { label: t("Worked out from others"), checked: way() === "expression", run: () => calculated.set(true) },
          ]}
        />
    </View>
  );
}
