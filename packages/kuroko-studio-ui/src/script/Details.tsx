// The form of what the caret is in, whichever editor it is in.

import { computed, type JSX, signal, Text, View } from "nsh";
import { StudioScript } from "kuroko/studio";

import { pickAsset } from "../files";
import type { DocNode, Json } from "../native/types";
import type { Studio } from "../studio";
import { Button, Field, Icon, IconButton, type IconName, Select, Suggest, TextInput } from "../ui";
import { Actions } from "./Actions";
import { CardForm, ExpressionSelect } from "./CardForm";
import { ConditionInput } from "./ConditionInput";
import { firstTest, writeCondition } from "./conditions";
import { directiveIcon, directiveName, directiveTitle } from "./directives";
import { characterOf } from "./glance";
import { headerValue, withHeaderValue } from "./header";
import {
  addBranch,
  change,
  changeOption,
  hasOtherwise,
  leadToNewPart,
  type Passage,
  passage,
  removeCondition,
  removeOption,
} from "./passage";
import { labelOptions } from "./variables";

const text = (value: unknown): string => (typeof value === "string" ? value : "");
const child = (block: DocNode, type: string) => block.content?.find((node) => node.type === type);

type Kind = "line" | "card" | "if" | "branch" | "option" | "label" | "scene";

function kindOf(at: Passage | null): Kind | null {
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
  return (
    <View class="h-7 flex-row items-center gap-2">
      <Icon name={props.icon} size="sm" class="tint-muted-foreground" />
      <Text role="header" class="flex-1 text-body font-semibold text-foreground">{props.title}</Text>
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
  const voices = () => {
    const { assets, unresolved } = studio.snapshot();
    const all = [...assets, ...unresolved].filter((asset) => asset.kind === "voice");
    return all.map(({ key }) => ({ value: key, title: key }));
  };
  const bring = async () => {
    const file = await pickAsset("voice");
    if (file === null) return;
    const placed = studio.importAsset("voice", value("voice") || null, file);
    const key = placed && studio.snapshot().assets.find((asset) => asset.file === placed)?.key;
    if (key) set({ voice: key });
  };
  return (
    <>
      <Title icon="speech" title="Line" />
      <Field layout="row" label="Speaker">
        <Select
          label="Speaker"
          options={cast().map(({ id, name }) => ({ value: id, title: name }))}
          value={characterOf(studio, value("speaker"))?.id ?? (value("speaker") || null)}
          onChange={(id) => {
            const next = cast().find((other) => other.id === id);
            // Another character has other expressions.
            if (next) set({ speaker: next.name, expression: null });
          }}
        />
      </Field>
      <Field layout="row" label="Expression">
        <ExpressionSelect
          studio={studio}
          character={value("speaker")}
          value={value("expression") || null}
          onChange={(expression) => set({ expression })}
        />
      </Field>
      <Field layout="row" label="Shown as">
        <TextInput
          label="Shown as"
          placeholder={value("speaker")}
          value={value("display_as")}
          onChange={(name) => set({ display_as: name.trim() || null })}
        />
      </Field>
      <Field layout="row" label="Voice">
        <View class="flex-row items-center gap-1">
          <Suggest
            class="flex-1"
            label="Voice"
            placeholder="none"
            options={voices()}
            value={value("voice")}
            onChange={(voice) => set({ voice })}
          />
          <If when={value("voice") !== ""}>
            <IconButton size="sm" icon="close" label="Take the voice away" onPress={() => set({ voice: null })} />
          </If>
          <IconButton size="sm" icon="export" label="Import a voice file" onPress={() => void bring()} />
        </View>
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
      <Title icon={directiveIcon(name())} title={directiveTitle(name())} />
      <CardForm studio={props.studio} source={source()} onChange={(next) => change(props.studio, props.at, { source: next })} />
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
      <Title icon="branch" title={first() ? "The lines below, only if" : "Or else, if"} />
      <CardForm studio={studio} source={source()} onChange={(next) => change(studio, props.at, { source: next })} />
      <If when={first()}>
        <View class="flex-row flex-wrap gap-1.5 border-t border-border pt-3">
          <Button size="sm" icon="plus" onPress={another}>Or else, if…</Button>
          <If when={!hasOtherwise(studio, props.at)}>
            <Button size="sm" icon="plus" onPress={() => addBranch(studio, props.at, "@else")}>Otherwise</Button>
          </If>
          <Button size="sm" variant="ghost" onPress={() => removeCondition(studio, props.at)}>Always show these lines</Button>
        </View>
      </If>
    </>
  );
}

function BranchForm(props: FormProps): JSX.Element {
  const otherwise = () => directiveName(sourceOf(props.at)) === "else";
  return (
    <>
      <Title icon="branch" title={otherwise() ? "Otherwise" : "The end of the condition"} />
      <Text class="text-note text-pretty text-muted-foreground">
        {otherwise()
          ? "The lines below are for when nothing above it holds."
          : "From here on the lines are for everybody again."}
      </Text>
    </>
  );
}

// Choices

const NEW_PART = "+";

function OptionForm(props: FormProps): JSX.Element {
  const { studio } = props;
  const option = () => props.at.block.content?.[props.at.option];
  const attrs = () => (option() && child(option()!, "option_effect")?.attrs) ?? {};
  const value = (name: string) => text(attrs()[name]);
  const words = () => {
    const parts = (option() && child(option()!, "option_text")?.content) ?? [];
    return parts.map((node) => node.text ?? "").join("");
  };
  const actions = () => (value("actions") ? StudioScript.actions(value("actions")) : []);
  const leads = (action: string) => directiveName(action) === "jump";
  const target = () => actions().find(leads)?.replace(/^@jump\s*/, "") ?? null;
  const others = () => actions().filter((action) => !leads(action));
  const set = (changed: { [name: string]: Json }) => changeOption(studio, props.at, changed);
  const goes = (to: string | null) => {
    if (to === NEW_PART) return leadToNewPart(studio, props.at, words());
    set({ actions: [...others(), ...(to === null ? [] : [`@jump ${to}`])].join("; ") });
  };
  return (
    <>
      <Title icon="choice" title={words().trim() === "" ? "Option" : `Option: ${words().trim()}`}>
        <IconButton size="sm" icon="trash" label="Remove this option" onPress={() => removeOption(studio, props.at)} />
      </Title>
      <Field layout="row" label="Leads to">
        <Select
          label="Leads to"
          clearable
          searchable
          placeholder="What comes below"
          options={[{ value: NEW_PART, title: "A new part" }, ...labelOptions(studio.snapshot(), props.at.file)]}
          value={target()}
          onChange={goes}
        />
      </Field>
      <Field label="Changes">
        <Actions
          studio={studio}
          source={others().join("; ")}
          allowed={["set", "call"]}
          label="Add a change"
          onChange={(source) => set({ actions: [source, ...(target() === null ? [] : [`@jump ${target()}`])].filter(Boolean).join("; ") })}
        />
      </Field>
      <Field label="Only if">
        <ConditionInput studio={studio} label="Only if" none="Always there" value={value("condition")} onChange={(condition) => set({ condition })} />
      </Field>
      <Field label="Off if">
        <ConditionInput
          studio={studio}
          label="Off if"
          none="Never"
          value={value("disabled_if")}
          onChange={(condition) => set(condition === null ? { disabled_if: null, hint: null } : { disabled_if: condition })}
        />
      </Field>
      <If when={value("disabled_if") !== ""}>
        <Field layout="row" label="Then says">
          <TextInput label="Then says" placeholder="why it is off" value={value("hint")} onChange={(hint) => set({ hint: hint.trim() || null })} />
        </Field>
      </If>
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
    taken.set(!valid ? "Letters, digits and _" : used ? "There is one already" : null);
    if (valid && !used && next !== id) change(studio, props.at, { label: next });
  };
  return (
    <>
      <Title icon="label" title="Label" />
      <Field layout="row" label="Title">
        <TextInput
          label="Title of the label"
          placeholder={value("label")}
          value={value("title")}
          onChange={(title) => change(studio, props.at, { title: title.trim() })}
        />
      </Field>
      <Field layout="row" label="Name" problem={taken()} hint="What jumps are written with.">
        <TextInput label="Name of the label" mono value={value("label")} onChange={rename} />
      </Field>
    </>
  );
}

function SceneForm(props: FormProps): JSX.Element {
  const raw = () => text(props.at.block.attrs?.["raw"]);
  return (
    <>
      <Title icon="scene" title="Scene" />
      <Field layout="row" label="Title">
        <TextInput
          label="Title of the scene"
          value={headerValue(raw(), "title")}
          onChange={(title) => title.trim() && change(props.studio, props.at, { raw: withHeaderValue(raw(), "title", title.trim()) })}
        />
      </Field>
    </>
  );
}
