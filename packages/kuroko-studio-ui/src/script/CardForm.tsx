import type { Accessor, JSX } from "nsh";
import { Text, View } from "nsh";
import { StudioScript } from "kuroko/studio";

import { pickAsset } from "../files";
import type { AssetKind, Card, Field as CardField, Snapshot } from "../native/types";
import type { Studio } from "../studio";
import { complain, Field, IconButton, NumberInput, type Option, Select, Suggest, Switch, TextInput } from "../ui";
import { fieldTitle, readCard } from "./directives";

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

/** The places a jump can go to, those of the scene at hand first. */
export function labelOptions(snapshot: Snapshot, file: string | null): Option[] {
  const here = snapshot.scenes.filter((scene) => scene.file === file);
  const elsewhere = snapshot.scenes.filter((scene) => scene.file !== file);
  return [
    ...here.flatMap((scene) => scene.labels.map((label) => ({ value: `#${label.id}`, title: label.title ?? label.id, group: "This scene" }))),
    ...elsewhere.flatMap((scene) =>
      scene.labels.map((label) => ({ value: `${scene.id}#${label.id}`, title: label.title ?? label.id, group: scene.title })),
    ),
  ];
}

export function variableOptions(snapshot: Snapshot): Option[] {
  const { variables, persistent_variables: kept } = snapshot.manifest;
  const paths = [...Object.keys(variables), ...Object.keys(kept).map((name) => `persistent.${name}`)];
  return paths.map((path) => ({ value: path, title: path }));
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
  const set = (key: string, value: string | null) => {
    try {
      const next = StudioScript.setField(props.source, key, value);
      if (next !== props.source) props.onChange(next);
    } catch (error) {
      complain("That does not go there", error);
    }
  };
  return (
    <View class="gap-3">
      <If when={problem() !== null}>
        <Field label="As it is written" problem={problem()}>
          <TextInput label="As it is written" mono value={props.source} onChange={props.onChange} />
        </Field>
      </If>
      <Each of={card()?.fields ?? []} key={(field) => field.key}>
        {(field) => <Value studio={props.studio} card={card} field={field} onChange={(value) => set(field().key, value)} />}
      </Each>
      <If when={card() !== null && card()!.fields.length === 0}>
        <Text class="text-note text-muted-foreground">There is nothing to choose here.</Text>
      </If>
    </View>
  );
}

interface ValueProps {
  studio: Studio;
  card: Accessor<Card | null>;
  field: Accessor<CardField>;
  onChange: (value: string | null) => void;
}

function Value(props: ValueProps): JSX.Element {
  const { field } = props;
  // A field keeps its kind for as long as the card keeps its directive.
  const { kind } = field();
  if (kind === "flag") {
    return (
      <Switch
        label={fieldTitle(field().key)}
        checked={field().value === "true"}
        onChange={(checked) => props.onChange(checked ? "true" : null)}
      />
    );
  }
  const expression = () => (kind === "expr" && field().value ? StudioScript.expressionProblem(field().value!) : null);
  return (
    <Field layout="row" label={fieldTitle(field().key)} problem={expression()}>
      <Control {...props} />
    </Field>
  );
}

function Control(props: ValueProps): JSX.Element {
  const { studio, field } = props;
  const label = fieldTitle(field().key);
  const value = () => field().value;
  const change = props.onChange;
  const first = field();
  const clearable = !first.required;
  const { snapshot } = studio;

  switch (first.kind) {
    case "asset":
      return <AssetSelect studio={studio} label={label} kind={first.asset} value={value()} onChange={change} />;
    case "character": {
      const cast = () => snapshot().characters;
      const who = () =>
        cast().find(({ id, name, aliases }) => [id, name, ...aliases].includes(value() ?? ""))?.id ?? value();
      const everyone = props.card()?.name === "hide" ? [{ value: "all", title: "Everyone" }] : [];
      return (
        <Select
          label={label}
          clearable={clearable}
          options={[...everyone, ...cast().map(({ id, name }) => ({ value: id, title: name }))]}
          value={who()}
          placeholder="Nobody"
          onChange={change}
        />
      );
    }
    case "expression": {
      const character = () => props.card()?.fields.find((other) => other.kind === "character")?.value;
      return <ExpressionSelect studio={studio} character={character() ?? null} value={value()} onChange={change} />;
    }
    case "choice":
      return (
        <Select
          label={label}
          clearable={clearable}
          options={named(first.options)}
          value={value()}
          placeholder="As usual"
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
              options={named(first.options)}
              value={now().name}
              placeholder="As usual"
              onChange={choose}
            />
            <If when={now().name !== null && now().name !== "none"}>
              <NumberInput
                class="w-22"
                label={`${label}, in seconds`}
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
              label="The mask it follows"
              kind="mask"
              value={now().mask}
              onChange={(mask) => mask && change(withTime("rule", now().seconds, mask))}
            />
          </If>
        </View>
      );
    }
    case "duration":
      return (
        <NumberInput
          label={`${label}, in seconds`}
          min={0}
          max={3600}
          step={0.1}
          placeholder="seconds, as usual"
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
          placeholder="as usual"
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
            { value: "true", title: "Yes" },
            { value: "false", title: "No" },
          ]}
          value={value()}
          placeholder="As usual"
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
            options={[...named(SLOTS), { value: "point", title: "A point" }]}
            value={at() ? "point" : value()}
            placeholder="Side by side with the others"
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
            label="How strongly"
            min={0}
            max={1}
            step={0.1}
            placeholder="strength"
            value={now().name === null ? null : Number(now().name)}
            onChange={(strength) => change(strength === null ? null : withTime(tidy(strength), now().seconds))}
          />
          <NumberInput
            class="flex-1"
            label="For how many seconds"
            min={0}
            max={60}
            step={0.1}
            placeholder="seconds"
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
          options={snapshot().calls.map((call) => ({ value: call, title: call }))}
          value={value() ?? ""}
          onChange={change}
        />
      );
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

function Point(props: { label: string; value: [number, number] | null; onChange: (value: string) => void }): JSX.Element {
  const set = (x: number, y: number) => props.onChange(`(${tidy(x)}, ${tidy(y)})`);
  return (
    <View class="flex-row gap-1.5">
      <NumberInput
        class="flex-1"
        label={`${props.label}, across`}
        min={-1}
        max={2}
        step={0.01}
        placeholder="across"
        value={props.value?.[0] ?? null}
        onChange={(x) => x !== null && set(x, props.value?.[1] ?? 0)}
      />
      <NumberInput
        class="flex-1"
        label={`${props.label}, down`}
        min={-1}
        max={2}
        step={0.01}
        placeholder="down"
        value={props.value?.[1] ?? null}
        onChange={(y) => y !== null && set(props.value?.[0] ?? 0, y)}
      />
    </View>
  );
}

/** The pictures or sounds of a kind, and those the script already names. */
function assetOptions({ assets, unresolved }: Snapshot, kind: AssetKind): Option[] {
  const there = assets.filter((asset) => asset.kind === kind);
  const missing = unresolved.filter((asset) => asset.kind === kind);
  return [
    ...there.map(({ key }) => ({ value: key, title: key, group: "In the game" })),
    ...missing.map(({ key }) => ({ value: key, title: key, group: "Still to be made" })),
  ];
}

interface AssetSelectProps {
  studio: Studio;
  label: string;
  kind: AssetKind;
  value: string | null;
  onChange: (value: string | null) => void;
}

/** A picture or a sound of the game, or a new one that is still to be made. */
function AssetSelect(props: AssetSelectProps): JSX.Element {
  const { studio, kind } = props;
  const bring = async () => {
    const file = await pickAsset(kind);
    if (file !== null) studio.importAsset(kind, props.value, file);
  };
  return (
    <View class="flex-row items-center gap-1">
      <Suggest
        class="flex-1"
        label={props.label}
        options={assetOptions(studio.snapshot(), kind)}
        value={props.value ?? ""}
        onChange={props.onChange}
      />
      <IconButton icon="export" label={`Import a file for ${props.value ?? "it"}`} onPress={() => void bring()} />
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
  const options = () => {
    const cast = props.studio.snapshot().characters;
    const card = cast.find(({ id, name, aliases }) => [id, name, ...aliases].includes(props.character ?? ""));
    return Object.keys(card?.expressions ?? {}).map((key) => ({ value: key, title: key }));
  };
  return (
    <Suggest
      label="Expression"
      options={options()}
      value={props.value ?? ""}
      placeholder="as before"
      onChange={props.onChange}
    />
  );
}
