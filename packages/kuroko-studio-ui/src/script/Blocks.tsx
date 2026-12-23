// How the nodes of the visual editor look, and the form that each opens. The functions that make their views are no
// components: a capital letter would make `nsh run` treat them as such.

import { cleanup, type JSX, type Signal, signal, Text, untracked, View } from "nsh";
import type { RichNodeViewProps } from "nsh/base";
import { StudioScript } from "kuroko/studio";

import { pickAsset } from "../files";
import type { CharacterCard, Json } from "../native/types";
import type { Studio } from "../studio";
import { Field, Icon, IconButton, type IconName, Popover, RING, Select, Suggest, TextInput } from "../ui";
import { Actions, LINE_ACTIONS, OPTION_ACTIONS } from "./Actions";
import { CardForm, ExpressionSelect } from "./CardForm";
import { directiveIcon, directiveName, directiveTitle, readCard, summary } from "./directives";
import type { Views, Visual } from "./visual";
import { readTag } from "./visual";

const text = (value: unknown): string => (typeof value === "string" ? value : "");

/** The character a script means by a name. */
export function characterOf(studio: Studio, name: string): CharacterCard | undefined {
  return studio.snapshot().characters.find((card) => [card.id, card.name, ...card.aliases].includes(name));
}

interface NodeFormProps {
  visual: Visual;
  node: RichNodeViewProps;
  /** What the form is of. */
  label: string;
  /** What shows in the script and opens the form. */
  face: JSX.Element;
  class?: string;
  children: JSX.Element;
}

/** A node with a form beside it. */
function NodeForm(props: NodeFormProps): JSX.Element {
  const open: Signal<boolean> = signal(false);
  cleanup(props.visual.form(() => props.node.getPos(), () => open.set(true)));
  return (
    <Popover
      label={props.label}
      open={open()}
      onOpenChange={(now) => {
        if (now) props.visual.attend(props.node.getPos());
        open.set(now);
        if (!now) props.visual.editor.focus();
      }}
      trigger={
        <View accessibilityLabel={props.label} class={`${RING} ${props.class ?? ""}`}>
          {props.face}
        </View>
      }
    >
      <If when={open()}>
        <View class="w-76 gap-3">{props.children}</View>
      </If>
    </Popover>
  );
}

// Lines

function speakerView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const { studio } = visual;
    const attrs = () => props.node.attrs as { [name: string]: Json };
    const card = () => characterOf(studio, text(attrs()["speaker"]));
    const shown = () => text(attrs()["display_as"]) || text(attrs()["speaker"]) || "Nobody";
    const label = () =>
      [shown(), text(attrs()["expression"]), attrs()["voice"] ? "voiced" : ""].filter(Boolean).join(", ");
    return (
      <NodeForm
        visual={visual}
        node={props}
        label={`Speaker: ${label()}`}
        class="group w-28 flex-row items-start @max-[460px]:w-full gap-2 rounded-(--radius-control) px-2 py-0.5 transition-colors duration-120 hover:bg-hover active:bg-press"
        face={
          <>
            <View
              class={`mt-2.25 size-2.5 rounded-full ${card() ? "" : "border border-warning"}`}
              style={card() ? { backgroundColor: card()!.theme_color } : undefined}
            />
            <View class="flex-1 @max-[460px]:flex-row @max-[460px]:items-baseline @max-[460px]:gap-2">
              <Text class="truncate text-body leading-7 font-semibold text-foreground">{shown()}</Text>
              <View class="flex-row items-center gap-1">
                <Text class="truncate shrink text-note text-faint">{text(attrs()["expression"])}</Text>
                <If when={attrs()["voice"]}>
                  <Icon name="sound" size="sm" class="tint-faint" />
                </If>
              </View>
            </View>
          </>
        }
      >
        <SpeakerForm
          studio={studio}
          speaker={text(attrs()["speaker"])}
          displayAs={text(attrs()["display_as"])}
          expression={text(attrs()["expression"])}
          voice={text(attrs()["voice"])}
          onChange={(changed) => props.updateAttributes(changed)}
        />
      </NodeForm>
    );
  };
}

export interface SpeakerFormProps {
  studio: Studio;
  speaker: string;
  displayAs: string;
  expression: string;
  voice: string;
  onChange: (changed: { [attr: string]: string | null }) => void;
}

/** Who says a line, and how. */
export function SpeakerForm(props: SpeakerFormProps): JSX.Element {
  const { studio } = props;
  const cast = () => studio.snapshot().characters;
  const card = () => characterOf(studio, props.speaker);
  const voices = () => {
    const { assets, unresolved } = studio.snapshot();
    const all = [...assets, ...unresolved].filter((asset) => asset.kind === "voice");
    return all.map(({ key }) => ({ value: key, title: key }));
  };
  const bring = async () => {
    const file = await pickAsset("voice");
    if (file === null) return;
    const placed = studio.importAsset("voice", props.voice || null, file);
    const key = placed && studio.snapshot().assets.find((asset) => asset.file === placed)?.key;
    if (key) props.onChange({ voice: key });
  };
  return (
    <View class="gap-3">
      <Field layout="row" label="Speaker">
        <Select
          label="Speaker"
          options={cast().map(({ id, name }) => ({ value: id, title: name }))}
          value={card()?.id ?? (props.speaker || null)}
          onChange={(id) => {
            const next = cast().find((other) => other.id === id);
            // Another character has other expressions.
            if (next) props.onChange({ speaker: next.name, expression: null });
          }}
        />
      </Field>
      <Field layout="row" label="Expression">
        <ExpressionSelect
          studio={studio}
          character={props.speaker}
          value={props.expression || null}
          onChange={(expression) => props.onChange({ expression })}
        />
      </Field>
      <Field layout="row" label="Shown as">
        <TextInput
          label="Shown as"
          placeholder={props.speaker}
          value={props.displayAs}
          onChange={(name) => props.onChange({ display_as: name.trim() || null })}
        />
      </Field>
      <Field layout="row" label="Voice">
        <View class="flex-row items-center gap-1">
          <Suggest
            class="flex-1"
            label="Voice"
            placeholder="none"
            options={voices()}
            value={props.voice}
            onChange={(voice) => props.onChange({ voice })}
          />
          <If when={props.voice !== ""}>
            <IconButton size="sm" icon="close" label="Take the voice away" onPress={() => props.onChange({ voice: null })} />
          </If>
          <IconButton size="sm" icon="export" label="Import a voice file" onPress={() => void bring()} />
        </View>
      </Field>
    </View>
  );
}

// Cards

function CardFace(props: { icon: IconName; name: string; selected: boolean; children: JSX.Element }): JSX.Element {
  return (
    <View
      class={`h-8 flex-row items-center gap-2 rounded-(--radius-control) border px-2 transition-colors duration-120 ${props.selected ? "border-accent bg-chosen" : "border-transparent bg-muted/70 hover:bg-hover active:bg-press"}`}
    >
      <Icon name={props.icon} size="sm" class={props.selected ? "tint-accent" : "tint-faint"} />
      <Text class="text-note text-muted-foreground">{props.name}</Text>
      {props.children}
    </View>
  );
}

/** What a directive says, in the order it says it. */
export function CardSummary(props: { studio: Studio; source: string }): JSX.Element {
  const parts = () => {
    const card = readCard(props.source);
    return typeof card === "string" ? [{ key: "source", text: props.source, strong: true }] : summary(card);
  };
  const missing = () => {
    const card = readCard(props.source);
    if (typeof card === "string") return false;
    const asset = card.fields.find((field) => field.kind === "asset");
    if (asset?.kind !== "asset") return false;
    return props.studio.snapshot().unresolved.some(({ kind, key }) => kind === asset.asset && key === asset.value);
  };
  return (
    <View class="flex-1 flex-row items-center gap-2 overflow-hidden">
      <Each of={parts().filter((part) => part.strong)} key={(part) => part.key}>
        {(part) => <Text class="truncate max-w-full shrink-0 text-note font-medium text-foreground">{part().text}</Text>}
      </Each>
      <Text class="truncate shrink text-note text-muted-foreground">
        {parts()
          .filter((part) => !part.strong)
          .map((part) => part.text)
          .join("   ")}
      </Text>
      <If when={missing()}>
        <View class="shrink-0 rounded-full border border-warning/50 px-1.5">
          <Text class="text-note text-warning">no file yet</Text>
        </View>
      </If>
    </View>
  );
}

function directiveView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const source = () => text((props.node.attrs as { [name: string]: Json })["source"]);
    const name = () => directiveName(source());
    return (
      <NodeForm
        visual={visual}
        node={props}
        label={`${directiveTitle(name())}: ${source().replace(/^@\w+\s*/, "") || "no values"}`}
        class="rounded-(--radius-control)"
        face={
          <CardFace icon={directiveIcon(name())} name={directiveTitle(name())} selected={props.selected}>
            <CardSummary studio={visual.studio} source={source()} />
          </CardFace>
        }
      >
        <CardForm studio={visual.studio} source={source()} onChange={(next) => props.updateAttributes({ source: next })} />
      </NodeForm>
    );
  };
}

// The scene and its parts

/** The value of a line `key: value` of a scene's header. */
function headerValue(raw: string, key: string): string {
  const value = new RegExp(`^${key}:[ \\t]*(.*)$`, "m").exec(raw)?.[1]?.trim() ?? "";
  try {
    return value.startsWith('"') ? (JSON.parse(value) as string) : value.replace(/^'(.*)'$/, "$1");
  } catch {
    return value;
  }
}

function withHeaderValue(raw: string, key: string, value: string): string {
  // As a plain scalar where YAML reads it as text, else quoted.
  const plain = /^[\p{L}][\p{L}\p{N} ,.'!?()-]*$/u.test(value) && !/^(true|false|null|yes|no|on|off)$/i.test(value);
  const line = `${key}: ${plain ? value : JSON.stringify(value)}`;
  const known = new RegExp(`^${key}:.*$`, "m");
  return known.test(raw) ? raw.replace(known, () => line) : `${raw}\n${line}`.trim();
}

function headerView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const raw = () => text((props.node.attrs as { [name: string]: Json })["raw"]);
    const title = () => headerValue(raw(), "title") || visual.studio.sceneInfo()?.title || "Untitled";
    return (
      <NodeForm
        visual={visual}
        node={props}
        label={`Scene: ${title()}`}
        class={`-mx-2 rounded-(--radius-control) px-2 py-1 transition-colors duration-120 hover:bg-hover active:bg-press ${props.selected ? "bg-chosen" : ""}`}
        face={
          <>
            <Text class="text-title font-semibold text-pretty text-foreground">{title()}</Text>
            <Text class="text-note text-faint">{headerValue(raw(), "id")}</Text>
          </>
        }
      >
        <Field label="Title">
          <TextInput
            label="Title of the scene"
            value={headerValue(raw(), "title")}
            onChange={(value) => value.trim() && props.updateAttributes({ raw: withHeaderValue(raw(), "title", value.trim()) })}
          />
        </Field>
      </NodeForm>
    );
  };
}

function labelView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const attrs = () => props.node.attrs as { [name: string]: Json };
    const id = () => text(attrs()["label"]);
    const title = () => text(attrs()["title"]);
    const info = () => visual.studio.sceneInfo()?.labels.find((label) => label.id === id());
    const taken = signal<string | null>(null);
    const rename = (name: string) => {
      const next = name.trim().toLowerCase().replaceAll(/[\s-]+/g, "_");
      const valid = /^[a-z_][a-z0-9_]*$/.test(next);
      const used = next !== id() && (visual.studio.sceneInfo()?.labels.some((label) => label.id === next) ?? false);
      taken.set(!valid ? "Letters, digits and _" : used ? "There is one already" : null);
      if (valid && !used && next !== id()) props.updateAttributes({ label: next });
    };
    return (
      <NodeForm
        visual={visual}
        node={props}
        label={`Label ${id()}${title() ? `: ${title()}` : ""}`}
        class={`-mx-2 mt-5 flex-row items-baseline gap-2 border-b border-border px-2 pb-1.5 transition-colors duration-120 hover:bg-hover active:bg-press ${props.selected ? "bg-chosen" : ""}`}
        face={
          <>
            <Text class="shrink text-heading font-semibold text-foreground">{title() || id()}</Text>
            <If when={title() !== ""}>
              <Text class="text-note text-faint">{`#${id()}`}</Text>
            </If>
            <View class="flex-1" />
            <If when={info() && !info()!.reachable}>
              <Text class="text-note text-warning">nothing leads here</Text>
            </If>
          </>
        }
      >
        <Field layout="row" label="Name" problem={taken()} hint="What jumps are written with.">
          <TextInput label="Name of the label" mono value={id()} onChange={rename} />
        </Field>
        <Field layout="row" label="Title">
          <TextInput
            label="Title of the label"
            placeholder={id()}
            value={title()}
            onChange={(value) => props.updateAttributes({ title: value.trim() })}
          />
        </Field>
      </NodeForm>
    );
  };
}

// Menus

function effectView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const attrs = () => props.node.attrs as { [name: string]: Json };
    const actions = () => (text(attrs()["actions"]) ? StudioScript.actions(text(attrs()["actions"])) : []);
    const set = (name: string, value: string) => props.updateAttributes({ [name]: value.trim() || null });
    const problem = (name: string) => {
      const source = text(attrs()[name]);
      return source ? StudioScript.expressionProblem(source) : null;
    };
    return (
      <NodeForm
        visual={visual}
        node={props}
        label={`What the option does: ${text(attrs()["actions"]) || "nothing yet"}`}
        class="max-w-90 flex-row flex-wrap items-center justify-end gap-1 rounded-(--radius-control) p-0.5 transition-colors duration-120 hover:bg-hover active:bg-press"
        face={
          <>
            <If when={attrs()["condition"]}>
              <Chip icon="branch" text={`if ${text(attrs()["condition"])}`} />
            </If>
            <If when={attrs()["disabled_if"]}>
              <Chip icon="branch" text={`off if ${text(attrs()["disabled_if"])}`} />
            </If>
            <Each of={actions()} key={(_, index) => index}>
              {(action) => (
                <Chip icon={directiveIcon(directiveName(action()))} text={action().replace(/^@\w+\s*/, "")} />
              )}
            </Each>
            <If when={actions().length === 0}>
              <Text class="px-1.5 text-note text-faint">does nothing yet</Text>
            </If>
          </>
        }
      >
        <Actions
          studio={visual.studio}
          source={text(attrs()["actions"])}
          allowed={OPTION_ACTIONS}
          onChange={(source) => props.updateAttributes({ actions: source })}
        />
        <Field layout="row" label="Only if" problem={problem("condition")}>
          <TextInput
            label="Only if"
            mono
            placeholder="always"
            value={text(attrs()["condition"])}
            onChange={(value) => set("condition", value)}
          />
        </Field>
        <Field layout="row" label="Off if" problem={problem("disabled_if")}>
          <TextInput
            label="Off if"
            mono
            placeholder="never"
            value={text(attrs()["disabled_if"])}
            onChange={(value) => set("disabled_if", value)}
          />
        </Field>
        <If when={attrs()["disabled_if"]}>
          <Field layout="row" label="Then says">
            <TextInput label="Then says" value={text(attrs()["hint"])} onChange={(value) => set("hint", value)} />
          </Field>
        </If>
      </NodeForm>
    );
  };
}

function Chip(props: { icon: IconName; text: string }): JSX.Element {
  return (
    <View class="h-5 max-w-60 flex-row items-center gap-1 rounded-(--radius-control) bg-muted px-1.5">
      <Icon name={props.icon} size="sm" class="tint-faint" />
      <Text class="truncate shrink text-note text-muted-foreground">{props.text}</Text>
    </View>
  );
}

// Tags within a line

const TAG_ICONS: [RegExp, IconName][] = [
  [/^\{w/, "clock"],
  [/^\{nw/, "next"],
  [/^\{do/, "effect"],
  [/^\{ruby/, "paragraph"],
  [/^\{\{/, "variable"],
  [/^<!--/, "comment"],
];

function tagText(source: string): string {
  const inside = source.replace(/^\{\{?|\}?\}$/g, "").trim();
  if (inside === "w") return "press";
  if (inside === "nw") return "goes on";
  if (inside.startsWith("w=")) return `${inside.slice(2)}s`;
  if (inside.startsWith("do:")) return inside.slice(3).trim().replaceAll("@", "");
  if (inside.startsWith("ruby:")) return inside.slice(5).replace("|", " · ");
  if (source.startsWith("<!--")) return source.slice(4, -3).trim();
  return inside;
}

function tagView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const source = () => text((props.node.attrs as { [name: string]: Json })["source"]);
    const icon = () => TAG_ICONS.find(([form]) => form.test(source()))?.[1] ?? "effect";
    const problem = signal<string | null>(null);
    const write = (next: string) => {
      const known = readTag(next.trim()) !== null;
      problem.set(known ? null : "This is no tag");
      if (known) props.updateAttributes({ source: next.trim() });
    };
    const staged = untracked(source).startsWith("{do:");
    return (
      <NodeForm
        visual={visual}
        node={props}
        label={`Tag ${source()}`}
        class={`h-5 max-w-72 flex-row items-center gap-1 rounded-(--radius-control) px-1.5 transition-colors duration-120 ${props.selected ? "bg-accent/20" : "bg-muted hover:bg-press"}`}
        face={
          <>
            <Icon name={icon()} size="sm" class="tint-faint" />
            {/* NSH leaves a text inside a line empty once its color changed out of sight: it is made anew when it is seen. */}
            <If when={visual.shown()}>
              <Text class="truncate shrink text-note text-muted-foreground">{tagText(source())}</Text>
            </If>
          </>
        }
      >
        <If
          when={staged}
          else={
            <Field label="Tag" problem={problem()}>
              <TextInput label="Tag" mono value={source()} onChange={write} />
            </Field>
          }
        >
          <Actions
            studio={visual.studio}
            source={source().replace(/^\{do:\s*|\}$/g, "")}
            allowed={LINE_ACTIONS}
            onChange={(actions) => {
              if (actions === "") props.deleteNode();
              else props.updateAttributes({ source: `{do: ${actions}}` });
            }}
          />
        </If>
      </NodeForm>
    );
  };
}

export const VIEWS: Views = {
  scene_header: headerView,
  label_heading: labelView,
  directive_card: directiveView,
  call_block: directiveView,
  speaker: speakerView,
  option_effect: effectView,
  tag: tagView,
};
