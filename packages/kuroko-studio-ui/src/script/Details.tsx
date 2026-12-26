// The form of what the caret is in, whichever editor it is in.

import { computed, type JSX, signal, Text, View } from "nsh";

import { bringFor } from "../library/Files";
import { fileOf } from "../library/hearing";
import type { Item } from "../library/items";
import { Hearable, ItsFile, Listen } from "../library/Listen";
import { actionsOf } from "../native/script";
import type { DocNode, Json } from "../native/types";
import type { Studio } from "../studio";
import { Button, Field, Icon, IconButton, type IconName, NumberInput, Select, shortened, Suggest, Switch, TextInput, Tooltip } from "../ui";
import { t } from "../words";
import { Actions, OPTION_ACTIONS } from "./Actions";
import { ExpressionSelect } from "./AssetSelect";
import { Branches } from "./Branches";
import { CardForm } from "./CardForm";
import { ConditionInput } from "./ConditionInput";
import { conditionWords, firstTest, writeCondition } from "./conditions";
import { callOf, directiveName, directiveTitle, LEADS, sourceIcon } from "./directives";
import { Folded } from "./Folded";
import { characterOf } from "./glance";
import { headerValue, withHeaderValue } from "./header";
import {
  addBranch,
  change,
  changeOption,
  fallBackTo,
  hasOtherwise,
  leadToNewPart,
  limitChoice,
  type Passage,
  passage,
  removeCondition,
  removeOption,
} from "./passage";
import { Simulate } from "./Simulate";
import { labelOptions } from "./variables";

const text = (value: unknown): string => (typeof value === "string" ? value : "");
const child = (block: DocNode, type: string) => block.content?.find((node) => node.type === type);

type Kind = "line" | "card" | "if" | "branch" | "option" | "label" | "scene";

/** Which form there is for a passage; `null` for one without. */
export function kindOf(at: Passage | null): Kind | null {
  switch (at?.block.type) {
    case "dialogue_block":
      return "line";
    case "choice_block":
      return "option";
    case "label_heading":
      return "label";
    case "scene_header":
      return "scene";
    case "directive_card":
    case "call_block": {
      const name = directiveName(text(at.block.attrs?.["source"]));
      if (name === "if" || name === "elif") return "if";
      return name === "else" || name === "endif" ? "branch" : "card";
    }
    default:
      return null;
  }
}

interface FormProps {
  studio: Studio;
  at: Passage;
}

const FORMS: { [kind in Kind]: (props: FormProps) => JSX.Element } = {
  line: LineForm,
  card: DirectiveForm,
  if: IfForm,
  branch: BranchForm,
  option: OptionForm,
  label: LabelForm,
  scene: SceneForm,
};

export interface DetailsProps {
  studio: Studio;
  /** What it says where there is nothing to change. */
  children?: JSX.Element;
}

/** What the passage at the caret is made of. */
export function Details(props: DetailsProps): JSX.Element {
  const { studio } = props;
  const at = computed(() => passage(studio));
  // Another form for another thing: a field keeps to what it was made for. And once more when the keyboard comes in.
  const form = computed(() => {
    const now = at();
    const kind = kindOf(now);
    if (kind === null) return [];
    const name = kind === "card" ? directiveName(text(now!.block.attrs?.["source"])) : "";
    return [{ kind, key: `${kind}:${name}:${studio.detailed()}` }];
  });
  return (
    <If when={form().length > 0} else={props.children}>
      <Each of={form()} key={({ key }) => key}>
        {(shown) => {
          const Form = FORMS[shown().kind];
          let last = at()!;
          // While the form goes away there is something else at the caret.
          const here = () => (kindOf(at()) === shown().kind ? (last = at()!) : last);
          return (
            <View class="gap-3">
              <Form studio={studio} at={here()} />
            </View>
          );
        }}
      </Each>
    </If>
  );
}

function Title(props: { icon: IconName; title: string; children?: JSX.Element }): JSX.Element {
  const { short, onLayout, onTextLayout } = shortened();
  return (
    <View class="h-7 flex-row items-center gap-2">
      <Icon name={props.icon} size="sm" class="tint-muted-foreground" />
      <View class="min-w-0 flex-1">
        <Text role="header" class="truncate text-body font-semibold text-foreground" onLayout={onLayout} onTextLayout={onTextLayout}>{props.title}</Text>
        <If when={short()}>
          <Tooltip label={props.title} />
        </If>
      </View>
      {props.children}
    </View>
  );
}

// Lines

function LineForm(props: FormProps): JSX.Element {
  const { studio } = props;
  const attrs = () => child(props.at.block, "speaker")?.attrs ?? {};
  const value = (name: string) => text(attrs()[name]);
  const cast = () => studio.snapshot().characters;
  const set = (changed: { [name: string]: Json }) => change(studio, props.at, changed, "speaker");
  const voice = (): Item => ({ kind: "voice", key: value("voice") });
  const voices = () => {
    const { assets, unresolved } = studio.snapshot();
    const all = [...assets, ...unresolved].filter((asset) => asset.kind === "voice");
    return all.map(({ key }) => ({ value: key, title: key }));
  };
  const bring = async () => {
    const key = await bringFor(studio, "voice", value("voice") || null);
    if (key !== null) set({ voice: key });
  };
  return (
    <>
      <Title icon="speech" title={t("Line")} />
      <Field layout="row" label={t("Speaker")}>
        <Select
          label={t("Speaker")}
          options={cast().map(({ id, name }) => ({ value: id, title: name }))}
          value={characterOf(studio, value("speaker"))?.id ?? (value("speaker") || null)}
          onChange={(id) => {
            const next = cast().find((other) => other.id === id);
            // Another character has other expressions.
            if (next) set({ speaker: next.name, expression: null });
          }}
        />
      </Field>
      <Field layout="row" label={t("Expression")}>
        <ExpressionSelect
          studio={studio}
          character={value("speaker")}
          value={value("expression") || null}

          onChange={(expression) => set({ expression })}
        />
      </Field>
      <Field layout="row" label={t("Voice")}>
        <View class="gap-0.5">
          <View class="flex-row items-center gap-1">
            <If when={value("voice") !== "" && fileOf(studio, voice()) !== null}>
              <Listen studio={studio} item={voice()} />
            </If>
            <Suggest
              class="flex-1"
              label={t("Voice")}
              trail={(option) => <Hearable studio={studio} item={{ kind: "voice", key: option.value }} />}
              placeholder={t("none")}
              options={voices()}
              value={value("voice")}
              onChange={(voice) => set({ voice })}
            />
            <If when={value("voice") !== ""}>
              <IconButton size="sm" icon="close" label={t("Take the voice away")} onPress={() => set({ voice: null })} />
            </If>
            <IconButton size="sm" icon="export" label={t("Import a voice file")} onPress={() => void bring()} />
        </View>
        <ItsFile studio={studio} item={voice()} />
        </View>
      </Field>
      <Field layout="row" label={t("Shown as")}>
        <TextInput
          label={t("Shown as")}
          placeholder={value("speaker")}
          value={value("display_as")}
          onChange={(name) => set({ display_as: name.trim() || null })}
        />
      </Field>
    </>
  );
}

// Directives

const sourceOf = (at: Passage) => text(at.block.attrs?.["source"]);

function DirectiveForm(props: FormProps): JSX.Element {
  const source = () => sourceOf(props.at);
  const name = () => directiveName(source());
  return (
    <>
      <Title icon={sourceIcon(source())} title={callOf(source())?.name ?? directiveTitle(name())} />
      <CardForm studio={props.studio} source={source()} onChange={(next) => change(props.studio, props.at, { source: next })} />
      <If when={callOf(source())?.returns ? callOf(source()) : null}>
        {(call) => <Branches studio={props.studio} at={props.at} call={call()} />}
      </If>
      <If when={props.studio.simulation === null ? null : callOf(source())}>{(call) => <Simulate studio={props.studio} call={call()} />}</If>
    </>
  );
}

function IfForm(props: FormProps): JSX.Element {
  const { studio } = props;
  const source = () => sourceOf(props.at);
  const first = () => directiveName(source()) === "if";
  const another = () => {
    const test = firstTest(studio.snapshot());
    addBranch(studio, props.at, `@elif ${test === null ? "true" : writeCondition({ any: false, tests: [test] })}`);
  };
  return (
    <>
      <Title icon="branch" title={first() ? t("The lines below, only if") : t("Or else, if")} />
      <CardForm studio={studio} source={source()} onChange={(next) => change(studio, props.at, { source: next })} />
      <If when={first()}>
        <View class="flex-row flex-wrap gap-1.5 border-t border-border pt-3">
          <Button size="sm" icon="plus" onPress={another}>{t("Or else, if…")}</Button>
          <If when={!hasOtherwise(studio, props.at)}>
            <Button size="sm" icon="plus" onPress={() => addBranch(studio, props.at, "@else")}>{t("Otherwise")}</Button>
          </If>
          <Button size="sm" variant="ghost" onPress={() => removeCondition(studio, props.at)}>{t("Always show these lines")}</Button>
        </View>
      </If>
    </>
  );
}

function BranchForm(props: FormProps): JSX.Element {
  const otherwise = () => directiveName(sourceOf(props.at)) === "else";
  return (
    <>
      <Title icon="branch" title={otherwise() ? t("Otherwise") : t("The end of the condition")} />
      <Text class="text-note text-pretty text-muted-foreground">
        {otherwise()
          ? t("The lines below are for when nothing above it holds.")
          : t("From here on the lines are for everybody again.")}
      </Text>
    </>
  );
}

// Choices

const NEW_PART = "+";
const BACK = "@return";

function OptionForm(props: FormProps): JSX.Element {
  const { studio } = props;
  const option = () => props.at.block.content?.[props.at.option];
  const attrs = () => (option() && child(option()!, "option_effect")?.attrs) ?? {};
  const value = (name: string) => text(attrs()[name]);
  const words = () => {
    const parts = (option() && child(option()!, "option_text")?.content) ?? [];
    return parts.map((node) => node.text ?? "").join("");
  };
  const actions = () => actionsOf(value("actions"));
  const leads = (action: string) => LEADS.includes(directiveName(action));
  /** What the option does last: where it goes. */
  const last = () => actions().find(leads) ?? null;
  const back = () => (last()?.startsWith(BACK) ? last() : null);
  const target = () => (back() === null ? (last()?.replace(/^@jump\s*/, "") ?? null) : BACK);
  const others = () => actions().filter((action) => !leads(action));
  const does = (before: string, last: string | null) => set({ actions: [before, last ?? ""].filter(Boolean).join("; ") });
  /** How many seconds there are to choose. */
  const limit = () => {
    const timeout = text(props.at.block.attrs?.["timeout"]);
    return timeout === "" ? null : Number.parseFloat(timeout);
  };
  const taken = () => {
    const options = props.at.block.content ?? [];
    return Math.max(0, options.findIndex((other) => other.attrs?.["fallback"] === true)) === props.at.option;
  };
  const set = (changed: { [name: string]: Json }) => changeOption(studio, props.at, changed);
  const goes = (to: string | null) => {
    if (to === NEW_PART) return leadToNewPart(studio, props.at, words());
    does(others().join("; "), to === null || to === BACK ? to : `@jump ${to}`);
  };
  return (
    <>
      <Title icon="choice" title={words().trim() === "" ? t("Option") : t("Option: %{words}", { words: words().trim() })}>
        <IconButton size="sm" icon="trash" label={t("Remove this option")} onPress={() => removeOption(studio, props.at)} />
      </Title>
      <Field layout="row" label={t("Leads to")}>
        <Select
          label={t("Leads to")}
          clearable
          searchable
          placeholder={t("What comes below")}
          options={[
            { value: NEW_PART, title: t("A new part") },
            { value: BACK, title: t("Back to where this part was called") },
            ...labelOptions(studio.snapshot(), props.at.file),
          ]}
          value={target()}
          onChange={goes}
        />
      </Field>
      <If when={back()}>
        {(source) => <CardForm studio={studio} source={source()} onChange={(next) => does(others().join("; "), next)} />}
      </If>
      {/* What there is none of takes one row. */}
      <Field layout={others().length === 0 ? "row" : "column"} label={t("Changes")}>
        <Actions
          studio={studio}
          source={others().join("; ")}
          allowed={OPTION_ACTIONS}
          label={t("Add a change")}
          onChange={(source) => does(source, last())}
        />
      </Field>
      <Field layout={value("condition") === "" ? "row" : "column"} label={t("Only if")}>
        <ConditionInput studio={studio} label={t("Only if")} none={t("Always there")} value={value("condition")} onChange={(condition) => set({ condition })} />
      </Field>
      <Folded id="option:off" title={t("Off if")} says={value("disabled_if") === "" ? t("Never") : conditionWords(value("disabled_if"))}>
        <ConditionInput
          studio={studio}
          label={t("Off if")}
          none={t("Never")}
          value={value("disabled_if")}
          onChange={(condition) => set(condition === null ? { disabled_if: null, hint: null } : { disabled_if: condition })}
        />
        <If when={value("disabled_if") !== ""}>
          <Field layout="row" label={t("Then says")}>
            <TextInput label={t("Then says")} placeholder={t("why it is off")} value={value("hint")} onChange={(hint) => set({ hint: hint.trim() || null })} />
          </Field>
        </If>
      </Folded>
      <Folded id="option:choice" title={t("The whole choice")} says={limit() === null ? t("As long as they like") : t("%{seconds} seconds to choose", { seconds: limit()! })}>
        <Field layout="row" label={t("Time to choose")} hint={t("Players can turn the clock off in the settings.")}>
          <NumberInput
            label={t("Time to choose, in seconds")}
            min={0.5}
            max={600}
            step={0.5}
            placeholder={t("as long as they like")}
            value={limit()}
            onChange={(seconds) => limitChoice(studio, props.at, seconds)}
          />
        </Field>
        <If when={limit() !== null}>
          <Switch
            label={t("Take this option when the time is over")}
            checked={taken()}
            onChange={(on) => on && fallBackTo(studio, props.at)}
          />
        </If>
      </Folded>
    </>
  );
}

// The scene and its parts

function LabelForm(props: FormProps): JSX.Element {
  const { studio } = props;
  const value = (name: string) => text(props.at.block.attrs?.[name]);
  const taken = signal<string | null>(null);
  const rename = (name: string) => {
    const id = value("label");
    const next = name.trim().toLowerCase().replaceAll(/[\s-]+/g, "_");
    const valid = /^[a-z_][a-z0-9_]*$/.test(next);
    const used = next !== id && (studio.sceneInfo()?.labels.some((label) => label.id === next) ?? false);
    taken.set(!valid ? t("Letters, digits and _") : used ? t("There is one already") : null);
    if (valid && !used && next !== id) change(studio, props.at, { label: next });
  };
  return (
    <>
      <Title icon="label" title={t("Label")} />
      <Field layout="row" label={t("Title")}>
        <TextInput
          label={t("Title of the label")}
          placeholder={value("label")}
          value={value("title")}
          onChange={(title) => change(studio, props.at, { title: title.trim() })}
        />
      </Field>
      <Field layout="row" label={t("Name")} problem={taken()} hint={t("What jumps are written with.")}>
        <TextInput label={t("Name of the label")} mono value={value("label")} onChange={rename} />
      </Field>
    </>
  );
}

function SceneForm(props: FormProps): JSX.Element {
  const raw = () => text(props.at.block.attrs?.["raw"]);
  return (
    <>
      <Title icon="scene" title={t("Scene")} />
      <Field layout="row" label={t("Title")}>
        <TextInput
          label={t("Title of the scene")}
          value={headerValue(raw(), "title")}
          onChange={(title) => title.trim() && change(props.studio, props.at, { raw: withHeaderValue(raw(), "title", title.trim()) })}
        />
      </Field>
    </>
  );
}
