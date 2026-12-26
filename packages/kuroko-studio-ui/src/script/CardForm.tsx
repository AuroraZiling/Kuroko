import { type Accessor, computed, type JSX, Text, View } from "nsh";
import { StudioScript } from "kuroko/studio";

import type { Layer } from "kuroko-player-ui";

import { Closeup } from "../library/Closeup";
import { facesOf } from "../library/commands";
import { layersOf, usualFace } from "../library/faces";
import { bringFor } from "../library/Files";
import { fileOf, HEARD } from "../library/hearing";
import { type Item, lookOf, spaced } from "../library/items";
import { Hearable, Listen } from "../library/Listen";
import { Stack } from "../library/Stack";
import { inFace, inField, othersOf } from "../library/trying";
import { setField } from "../native/script";
import type { AssetKind, Card, CharacterCard, Field as CardField, Snapshot } from "../native/types";
import type { Studio } from "../studio";
import { colorsOf } from "../look/colors";
import { ColorInput, complain, Field, IconButton, NumberInput, type Option, Select, Suggest, Switch, TextInput } from "../ui";
import { listed } from "../wording";
import { t, told, w } from "../words";
import { ConditionInput } from "./ConditionInput";
import { numberOf, typeOf, unquoted } from "./conditions";
import { directiveName, fieldTitle, readCard, sorted } from "./directives";
import { Folded } from "./Folded";
import { characterOf } from "./glance";
import { labelOptions, variableOptions } from "./variables";

const SLOTS = ["far_left", "left", "center_left", "center", "center_right", "right", "far_right"];
const words = (name: string) => {
  const text = name.replaceAll("_", " ");
  return text.charAt(0).toUpperCase() + text.slice(1);
};
const named = (names: readonly string[]): Option[] => names.map((value) => ({ value, title: words(value) }));

/** `fade(0.4s)` as its name and its seconds; the same for `0.7(0.5s)`, and for `rule("clock", 0.4s)` with its mask. */
function timed(value: string | null): { name: string | null; mask: string | null; seconds: number | null } {
  const parts = /^([^(]+)(?:\((?:"([^"]*)")?\s*,?\s*(?:([\d.]+)(ms|s)?)?\))?$/.exec(value?.trim() ?? "");
  if (!parts) return { name: value, mask: null, seconds: null };
  const time = parts[3] === undefined ? null : Number(parts[3]) * (parts[4] === "ms" ? 0.001 : 1);
  return { name: parts[1]!, mask: parts[2] ?? null, seconds: time };
}

function withTime(name: string, seconds: number | null, mask: string | null = null): string {
  const inside = [...(mask === null ? [] : [`"${mask}"`]), ...(seconds === null ? [] : [`${tidy(seconds)}s`])];
  return inside.length === 0 ? name : `${name}(${inside.join(", ")})`;
}
const tidy = (value: number) => String(Math.round(value * 1000) / 1000);

/** `(0.5, 1)` as its numbers. */
function point(value: string | null): [number, number] | null {
  const parts = /^\(\s*(-?[\d.]+)\s*,\s*(-?[\d.]+)\s*\)$/.exec(value?.trim() ?? "");
  return parts ? [Number(parts[1]), Number(parts[2])] : null;
}

export interface CardFormProps {
  studio: Studio;
  /** The directive as it is written. */
  source: string;
  onChange: (source: string) => void;
}

/** A directive as a form, in the order it is written. */
export function CardForm(props: CardFormProps): JSX.Element {
  const read = () => readCard(props.source);
  const card = (): Card | null => {
    const now = read();
    return typeof now === "string" ? null : now;
  };
  const problem = () => {
    const now = read();
    return typeof now === "string" ? now : null;
  };
  const set = (...changes: [key: string, value: string | null][]) => {
    try {
      const next = changes.reduce((source, [key, value]) => setField(source, key, value), props.source);
      if (next !== props.source) props.onChange(next);
    } catch (error) {
      complain(t("That does not go there"), error);
    }
  };
  const fields = computed(() => {
    const now = card();
    return now === null ? { common: [], more: [] } : sorted(now);
  });
  /** What of the fold is not as usual. */
  const given = () =>
    listed(
      fields()
        .more.filter(({ value }) => value !== null)
        .map((field) => (field.kind === "number" ? `${fieldTitle(field)} ${field.value}` : fieldTitle(field))),
    ) || t("As usual");
  return (
    <View class="gap-3">
      <If when={problem() !== null}>
        <Field label={t("As it is written")} problem={problem()}>
          <TextInput label={t("As it is written")} mono value={props.source} onChange={props.onChange} />
        </Field>
      </If>
      <If when={directiveName(props.source) === "set" ? card() : null}>
        {(now) => <Change studio={props.studio} card={now} onChange={set} />}
      </If>
      <If when={directiveName(props.source) !== "set"}>
        <Each of={fields().common} key={(field) => field.key}>
          {(field) => <Value studio={props.studio} card={card} field={field} line={props.source} onChange={(value) => set([field().key, value])} />}
        </Each>
        <If when={fields().more.length > 0}>
          <Folded id={`card:${directiveName(props.source)}`} title={t("More")} says={given()}>
            <Each of={fields().more} key={(field) => field.key}>
              {(field) => <Value studio={props.studio} card={card} field={field} onChange={(value) => set([field().key, value])} />}
            </Each>
          </Folded>
        </If>
      </If>
      <If when={card() !== null && card()!.fields.length === 0}>
        <Text class="text-note text-muted-foreground">{t("There is nothing to choose here.")}</Text>
      </If>
    </View>
  );
}

/** One value of a directive by itself, where the directive has it. */
export function OneValue(props: CardFormProps & { name: string }): JSX.Element {
  const card = (): Card | null => {
    const now = readCard(props.source);
    return typeof now === "string" ? null : now;
  };
  const set = (value: string | null) => {
    try {
      const next = setField(props.source, props.name, value);
      if (next !== props.source) props.onChange(next);
    } catch (error) {
      complain(t("That does not go there"), error);
    }
  };
  return (
    <If when={card()?.fields.find(({ key }) => key === props.name)}>
      {(field) => <Value studio={props.studio} card={card} field={field} onChange={set} />}
    </If>
  );
}

interface ValueProps {
  studio: Studio;
  card: Accessor<Card | null>;
  field: Accessor<CardField>;
  /** The directive as it is written: a sound is heard as that says. */
  line?: string;
  onChange: (value: string | null) => void;
}

function Value(props: ValueProps): JSX.Element {
  const { field } = props;
  // A field keeps its kind for as long as the card keeps its directive.
  const { kind } = field();
  if (kind === "flag") {
    return (
      <Switch
        label={fieldTitle(field())}
        checked={field().value === "true"}
        onChange={(checked) => props.onChange(checked ? "true" : null)}
      />
    );
  }
  if (field().key === "condition") {
    return (
      <ConditionInput studio={props.studio} label={t("When")} value={field().value ?? ""} onChange={(value) => value !== null && props.onChange(value)} />
    );
  }
  const expression = () => (kind === "expr" && field().value ? StudioScript.expressionProblem(field().value!) : null);
  return (
    <Field layout="row" label={fieldTitle(field())} problem={expression()}>
      <Control {...props} />
    </Field>
  );
}

function Control(props: ValueProps): JSX.Element {
  const { studio, field } = props;
  const label = fieldTitle(field());
  const value = () => field().value;
  const change = props.onChange;
  const first = field();
  const clearable = !first.required;
  const { snapshot } = studio;

  switch (first.kind) {
    case "asset":
      return <AssetSelect studio={studio} label={label} kind={first.asset} value={value()} line={props.line} onChange={change} />;
    case "character": {
      const cast = () => snapshot().characters;
      const who = () =>
        cast().find(({ id, name, aliases }) => [id, name, ...aliases].includes(value() ?? ""))?.id ?? value();
      const everyone = props.card()?.name === "hide" ? [{ value: "all", title: t("Everyone") }] : [];
      return (
        <Select
          label={label}
          clearable={clearable}
          options={[...everyone, ...cast().map(({ id, name }) => ({ value: id, title: name }))]}
          value={who()}
          placeholder={t("Nobody")}
          onChange={change}
        />
      );
    }
    case "expression": {
      const character = () => props.card()?.fields.find((other) => other.kind === "character")?.value;
      return <ExpressionSelect studio={studio} character={character() ?? null} value={value()} onChange={change} />;
    }
    case "outfit":
    case "pose": {
      const names = (): readonly string[] => {
        const card = characterOf(studio, props.card()?.fields.find((other) => other.kind === "character")?.value ?? "");
        return (first.kind === "outfit" ? card?.outfits : card?.poses) ?? [];
      };
      const said = () => variableOptions(snapshot()).filter((option) => typeOf(snapshot(), option.value) === "string");
      return (
        <Select
          label={label}
          clearable
          options={[
            ...names().map((name) => ({ value: name, title: spaced(name) })),
            ...said().map(({ value }) => ({ value: `{{${value}}}`, title: value, group: t("What a variable says") })),
          ]}
          value={value()}
          placeholder={t("As before")}
          onChange={change}
        />
      );
    }
    case "choice":
      return (
        <Select
          label={label}
          clearable={clearable}
          options={[...named(first.options), ...(first.key === "effect" ? ownOnes(snapshot(), "effect", "particle") : [])]}
          value={value()}
          placeholder={t("As usual")}
          onChange={change}
        />
      );
    case "animation": {
      const now = () => timed(value());
      const choose = (name: string | null) => {
        if (name === null) return change(null);
        // A rule follows a picture: the first there is, until another is chosen.
        const mask = name === "rule" ? (assetOptions(snapshot(), "mask")[0]?.value ?? "clock") : null;
        change(withTime(name, now().seconds, mask));
      };
      return (
        <View class="gap-1.5">
          <View class="flex-row gap-1.5">
            <Select
              class="flex-1"
              label={label}
              clearable
              options={[...named(first.options), ...(first.key === "transition" ? ownOnes(snapshot(), "transition") : [])]}
              value={now().name}
              placeholder={t("As usual")}
              onChange={choose}
            />
            <If when={now().name !== null && now().name !== "none"}>
              <NumberInput
                class="w-18"
                label={t("%{label}, in seconds", { label })}
                min={0}
                max={60}
                step={0.1}
                placeholder="s"
                value={now().seconds}
                onChange={(seconds) => change(withTime(now().name!, seconds, now().mask))}
              />
            </If>
          </View>
          <If when={now().name === "rule"}>
            <AssetSelect
              studio={studio}
              label={t("The mask it follows")}
              kind="mask"
              value={now().mask}
              onChange={(mask) => mask && change(withTime("rule", now().seconds, mask))}
            />
          </If>
        </View>
      );
    }
    case "subject":
      return (
        <Select
          label={label}
          clearable={clearable}
          options={subjects(snapshot(), first.camera)}
          value={value()}
          placeholder={t("The whole stage")}
          onChange={change}
        />
      );
    case "keyframes": {
      const who = () => props.card()?.fields.find((other) => other.kind === "subject")?.value ?? null;
      return <MovementSelect studio={studio} label={label} value={value()} who={who()} onChange={change} />;
    }
    case "tint": {
      const colored = () => value()?.startsWith("#") ?? false;
      return (
        <View class="gap-1.5">
          <Select
            label={label}
            clearable
            options={[
              { value: "none", title: t("None") },
              { value: "color", title: t("A color") },
            ]}
            value={colored() ? "color" : value()}
            placeholder={t("As before")}
            onChange={(next) => change(next === "color" ? "#ffd9b0" : next)}
          />
          <If when={colored()}>
            <ColorInput label={label} swatches={colorsOf(snapshot())} value={value()!} onChange={change} />
          </If>
        </View>
      );
    }
    case "duration":
      return (
        <NumberInput
          label={t("%{label}, in seconds", { label })}
          min={0}
          max={3600}
          step={0.1}
          placeholder={t("seconds, as usual")}
          value={value() === null ? null : Number.parseFloat(value()!)}
          onChange={(seconds) => (seconds !== null || clearable) && change(seconds === null ? null : `${tidy(seconds)}s`)}
        />
      );
    case "number":
      return (
        <NumberInput
          label={label}
          min={first.min}
          max={first.max}
          step={first.step}
          placeholder={t("as usual")}
          value={value() === null ? null : Number(value())}
          onChange={(next) => change(next === null ? null : tidy(next))}
        />
      );
    case "bool":
      return (
        <Select
          label={label}
          clearable={clearable}
          options={[
            { value: "true", title: t("Yes") },
            { value: "false", title: t("No") },
          ]}
          value={value()}
          placeholder={t("As usual")}
          onChange={change}
        />
      );
    case "placement": {
      const at = () => point(value());
      return (
        <View class="gap-1.5">
          <Select
            label={label}
            clearable={clearable}
            options={[...named(SLOTS), { value: "point", title: t("A point") }]}
            value={at() ? "point" : value()}
            placeholder={props.card()?.name === "prop" ? t("Where it is, or in the middle") : t("Side by side with the others")}
            onChange={(slot) => change(slot === "point" ? "(0.5, 1)" : slot)}
          />
          <If when={at()}>{(now) => <Point label={label} value={now()} onChange={change} />}</If>
        </View>
      );
    }
    case "point":
      return <Point label={label} value={point(value())} onChange={change} />;
    case "shake": {
      const now = () => timed(value());
      return (
        <View class="flex-row gap-1.5">
          <NumberInput
            class="flex-1"
            label={t("How strongly")}
            min={0}
            max={1}
            step={0.1}
            placeholder={t("strength")}
            value={now().name === null ? null : Number(now().name)}
            onChange={(strength) => change(strength === null ? null : withTime(tidy(strength), now().seconds))}
          />
          <NumberInput
            class="flex-1"
            label={t("For how many seconds")}
            min={0}
            max={60}
            step={0.1}
            placeholder={t("seconds")}
            value={now().seconds}
            onChange={(seconds) => now().name !== null && change(withTime(now().name!, seconds))}
          />
        </View>
      );
    }
    case "variable":
      return <Suggest label={label} options={variableOptions(snapshot())} value={value() ?? ""} onChange={change} />;
    case "label":
      return (
        <Suggest label={label} options={labelOptions(snapshot(), studio.scene())} value={value() ?? ""} onChange={change} />
      );
    case "call":
      return (
        <Suggest
          label={label}
          options={[
            ...labelOptions(snapshot(), studio.scene()),
            ...snapshot().calls.map((call) => ({ value: call, title: call, group: t("The game's own screens") })),
          ]}
          value={value() ?? ""}
          onChange={change}
        />
      );
    case "param":
      return (
        <TextInput
          label={label}
          placeholder={first.usual === null ? undefined : t("%{usual}, as usual", { usual: first.usual })}
          value={value() ?? ""}
          onChange={(next) => (next.trim() !== "" || clearable) && change(next.trim() || null)}
        />
      );
    case "local":
    case "expr":
    case "args":
      return (
        <TextInput
          label={label}
          mono
          value={value() ?? ""}
          onChange={(next) => (next.trim() !== "" || clearable) && change(next.trim() || null)}
        />
      );
    default:
      return (
        <TextInput
          label={label}
          value={value() ?? ""}
          onChange={(next) => (next.trim() !== "" || clearable) && change(next.trim() || null)}
        />
      );
  }
}

const NUMBER_OPS: Option[] = [
  { value: "+=", title: w("Goes up by") },
  { value: "-=", title: w("Goes down by") },
  { value: "=", title: w("Becomes") },
  { value: "*=", title: w("Is multiplied by") },
];

interface ChangeProps {
  studio: Studio;
  card: Accessor<Card>;
  onChange: (...changes: [key: string, value: string][]) => void;
}

/** What is noted down: a variable, and what becomes of it. */
function Change(props: ChangeProps): JSX.Element {
  const { snapshot } = props.studio;
  const value = (key: string) => props.card().fields.find((field) => field.key === key)?.value ?? "";
  const type = () => typeOf(snapshot(), value("var"));
  const counts = () => type() === "int" || type() === "float";
  const number = () => (counts() ? numberOf(value("value")) : null);
  const words = () => (type() === "string" ? unquoted(value("value")) : null);
  const yes = () => type() === "bool" && ["true", "false"].includes(value("value"));
  const choose = (variable: string) => {
    const next = typeOf(snapshot(), variable.trim());
    if (next === type() || next === null) return props.onChange(["var", variable.trim()]);
    // What was written for another kind of variable does not fit this one.
    const fits = { bool: ["=", "true"], string: ["=", '""'], list: ["=", "[]"], int: ["+=", "1"], float: ["+=", "1"] } as const;
    const [op, to] = fits[next];
    props.onChange(["var", variable.trim()], ["op", op], ["value", to]);
  };
  return (
    <View class="@container gap-1.5" role="group" accessibilityLabel={t("What changes")}>
      <View class="gap-1.5 @min-[400px]:flex-row">
        <View class="min-w-0 @min-[400px]:flex-1">
          <Suggest label={t("Variable")} options={variableOptions(snapshot())} value={value("var")} onChange={choose} />
        </View>
        <View class="min-w-0 flex-row gap-1.5 @min-[400px]:flex-1">
          <If when={yes()}>
            <Select
              class="flex-1"
              label={t("Becomes")}
              options={[
                { value: "true", title: t("Becomes yes") },
                { value: "false", title: t("Becomes no") },
              ]}
              value={value("value")}
              onChange={(next) => next !== null && props.onChange(["value", next])}
            />
          </If>
          <If when={!yes()}>
            <Select
              class="flex-1"
              label={t("How")}
              options={type() === "string" && value("op") === "=" ? told(NUMBER_OPS.filter(({ value }) => value === "=")) : told(NUMBER_OPS)}
              value={value("op")}
              onChange={(op) => op !== null && props.onChange(["op", op])}
            />
            <If when={number() !== null}>
              <NumberInput
                class="flex-1"
                label={t("Value")}
                value={number()}
                onChange={(next) => next !== null && props.onChange(["value", tidy(next)])}
              />
            </If>
            <If when={words() !== null}>
              <TextInput
                class="flex-1"
                label={t("Value")}
                value={words()!}
                onChange={(next) => props.onChange(["value", JSON.stringify(next)])}
              />
            </If>
            <If when={number() === null && words() === null}>
              <TextInput
                class="flex-1"
                label={t("Value")}
                mono
                value={value("value")}
                onChange={(next) => next.trim() !== "" && props.onChange(["value", next.trim()])}
              />
            </If>
          </If>
        </View>
      </View>
      <If when={value("value") !== "" && StudioScript.expressionProblem(value("value"))}>
        {(problem) => <Text class="text-note text-destructive">{problem()}</Text>}
      </If>
    </View>
  );
}

function Point(props
: { label: string; value: [number, number] | null; onChange: (value: string) => void }): JSX.Element {
  const set = (x: number, y: number) => props.onChange(`(${tidy(x)}, ${tidy(y)})`);
  return (
    <View class="flex-row gap-1.5">
      <NumberInput
        class="flex-1"
        label={t("%{label}, across", { label: props.label })}
        min={-1}
        max={2}
        step={0.01}
        placeholder={t("across")}
        value={props.value?.[0] ?? null}
        onChange={(x) => x !== null && set(x, props.value?.[1] ?? 0)}
      />
      <NumberInput
        class="flex-1"
        label={t("%{label}, down", { label: props.label })}
        min={-1}
        max={2}
        step={0.01}
        placeholder={t("down")}
        value={props.value?.[1] ?? null}
        onChange={(y) => y !== null && set(props.value?.[0] ?? 0, y)}
      />
    </View>
  );
}

/** What of these kinds the game brings itself. */
const ownOnes = ({ assets }: Snapshot, ...kinds: AssetKind[]): Option[] =>
  assets.flatMap(({ kind, key }) => (kind !== null && kinds.includes(kind) ? [{ value: key, title: words(key), group: t("The game's own") }] : []));

/** What moves by itself, who that is, and how else they may be: the props among them are those of the script. */
function subjects({ assets, characters, unresolved }: Snapshot, camera: boolean): Option[] {
  const things = [...assets, ...unresolved].filter(({ kind }) => kind === "prop");
  return [
    ...(camera ? [{ value: "camera", title: t("The camera") }] : []),
    ...characters.map(({ id, name }) => ({ value: id, title: name, group: t("People") })),
    ...things.map(({ key }) => ({ value: `prop:${key}`, title: spaced(key), group: t("Props") })),
  ];
}

/** A movement of the game's, or a new one, with the way to where it is made. */
function MovementSelect(props: { studio: Studio; label: string; value: string | null; who: string | null; onChange: (value: string) => void }): JSX.Element {
  const { studio } = props;
  const names = () => Object.keys(studio.snapshot().animations);
  const known = () => names().includes(props.value ?? "");
  const work = () => {
    if (known()) return studio.motion.open(props.value!, props.who);
    const made = studio.addAnimation(props.value === null || props.value === "stop" ? t("movement") : props.value, props.who);
    if (made !== null) props.onChange(made);
  };
  return (
    <View class="flex-row items-center gap-1">
      <Suggest
        class="flex-1"
        label={props.label}
        options={[...names().map((name) => ({ value: name, title: spaced(name) })), { value: "stop", title: t("Stands still"), group: t("What repeats, ends") }]}
        value={props.value ?? ""}
        onChange={(value) => value !== null && value !== "" && props.onChange(value)}
      />
      <IconButton icon={known() ? "move" : "plus"} label={known() ? t("Change this movement") : t("Make this movement")} onPress={work} />
    </View>
  );
}

/** The pictures or sounds of a kind, and those the script already names. */
function assetOptions({ assets, unresolved }: Snapshot, kind: AssetKind): Option[] {
  const there = assets.filter((asset) => asset.kind === kind);
  const missing = unresolved.filter((asset) => asset.kind === kind);
  return [
    ...there.map(({ key }) => ({ value: key, title: key, group: t("In the game") })),
    ...missing.map(({ key }) => ({ value: key, title: key, group: t("Still to be made") })),
  ];
}

export interface AssetSelectProps {
  studio: Studio;
  label: string;
  kind: AssetKind;
  value: string | null;
  placeholder?: string;
  /** The line of the script it is in: a sound is heard as that says. */
  line?: string;
  onChange: (value: string | null) => void;
}

/** A picture or a sound of the game, or a new one that is still to be made. All of them can be tried before one is chosen. */
export function AssetSelect(props: AssetSelectProps): JSX.Element {
  const { studio } = props;
  const bring = async () => {
    // What is behind everyone is a background at one line, and an event picture at the next.
    const { kind, value } = props;
    const key = await bringFor(studio, kind, value);
    if (key !== null && key !== value) props.onChange(key);
  };
  const heard = () => HEARD.includes(props.kind);
  const item = (key: string) => ({ kind: props.kind, key }) as Item;
  const now = () => (props.value === null || props.value === "" ? null : props.value);
  const show = (key: string) =>
    studio.viewer.show(item(key), () => othersOf(studio, item(now() ?? key)), "alone", inField(studio, props.kind, now(), now, props.onChange));
  return (
    <View class="flex-row items-center gap-1">
      <If when={heard() && now() !== null && fileOf(studio, item(now()!)) !== null}>
        <Listen studio={studio} item={item(now()!)} line={props.line} />
      </If>
      <If when={!heard() && now() !== null}>
        <IconButton size="sm" icon="expand" label={t("Preview %{name}", { name: spaced(now()!) })} onPress={() => show(now()!)} />
      </If>
      <Suggest
        class="flex-1"
        label={props.label}
        lead={heard() ? undefined : (option) => <Thumb layers={lookOf(studio, item(option.value)).layers} />}
        trail={(option) =>
          heard() ? (
            <Hearable studio={studio} item={item(option.value)} />
          ) : (
            <Large name={option.title} onPress={() => show(option.value)} />
          )
        }
        options={assetOptions(studio.snapshot(), props.kind)}
        value={props.value ?? ""}
        placeholder={props.placeholder}
        onChange={props.onChange}
      />
      <IconButton icon="export" label={props.value ? t("Import a file for %{key}", { key: props.value }) : t("Import a file for it")} onPress={() => void bring()} />
    </View>
  );
}

/** An option as it looks. */
function Thumb(props: { layers: readonly Layer[]; character?: CharacterCard }): JSX.Element {
  return (
    <View class={`overflow-hidden rounded-sm bg-track ${props.character ? "size-7" : "h-5 w-8.5"}`}>
      <If when={props.layers.length > 0 ? props.character : undefined} else={<Stack layers={[...props.layers]} fit="cover" at="center" />}>
        {(character) => <Closeup character={character()} layers={[...props.layers]} />}
      </If>
    </View>
  );
}

/** Shows an option large, without choosing it. */
function Large(props: { name: string; onPress: () => void }): JSX.Element {
  return (
    <View class="opacity-0 group-focus:opacity-100 group-hover:opacity-100">
      <IconButton size="sm" icon="expand" label={t("Preview %{name}", { name: spaced(props.name) })} onPress={props.onPress} />
    </View>
  );
}

export interface ExpressionSelectProps {
  studio: Studio;
  /** An id, a name or an alias. */
  character: string | null;
  value: string | null;
  onChange: (value: string | null) => void;
}

/** One of a character's faces, or a new one that is still to be drawn. */
export function ExpressionSelect(props: ExpressionSelectProps): JSX.Element {
  const { studio } = props;
  const card = () => studio.snapshot().characters.find(({ id, name, aliases }) => [id, name, ...aliases].includes(props.character ?? ""));
  const options = () => Object.keys(card()?.expressions ?? {}).map((key) => ({ value: key, title: key }));
  const now = () => (props.value === "" ? null : props.value);
  const show = (expression: string) => {
    const who = card();
    if (who === undefined) return;
    studio.viewer.show({ kind: "character", key: who.id, expression }, () => facesOf(who), "alone", inFace(now(), now, props.onChange));
  };
  return (
    <View class="flex-row items-center gap-1">
      <If when={card()}>
        {(who) => <IconButton size="sm" icon="expand" label={t("Preview %{name}", { name: `${who().name} ${spaced(now() ?? usualFace(who()))}` })} onPress={() => show(now() ?? usualFace(who()))} />}
      </If>
      <Suggest
        class="flex-1"
        label={t("Expression")}
        lead={(option) => <Thumb character={card()} layers={layersOf(studio, card(), option.value)} />}
        trail={(option) => <Large name={option.title} onPress={() => show(option.value)} />}
        options={options()}
        value={props.value ?? ""}
        placeholder={t("as before")}
        onChange={props.onChange}
      />
    </View>
  );
}
