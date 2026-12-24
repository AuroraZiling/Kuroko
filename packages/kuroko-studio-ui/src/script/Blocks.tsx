// How the nodes of the visual editor look. The functions that make their views are no components: a capital letter
// would make `nsh run` treat them as such.

import { cleanup, computed, type JSX, type Signal, signal, Text, untracked, View } from "nsh";
import { Button as Base, type RichNodeViewProps } from "nsh/base";

import { actionsOf } from "../native/script";
import type { Json } from "../native/types";
import type { Studio } from "../studio";
import { ContextMenu, Field, Icon, type IconName, Popover, RING, Select, TextInput, Tooltip } from "../ui";
import { Actions, LINE_ACTIONS } from "./Actions";
import { ChipRow, Fact } from "./Chips";
import { commandsOf } from "./commands";
import { conditionWords } from "./conditions";
import { directiveName, inRow, LEADS, readCard, sourceIcon, wordsOf } from "./directives";
import { FormBeside } from "./FormBeside";
import { characterOf, glance, labelTitle } from "./glance";
import { headerValue } from "./header";
import type { Views, Visual } from "./visual";
import { readTag, termTag } from "./visual";

const text = (value: unknown): string => (typeof value === "string" ? value : "");

/** Where text starts, past the column of the speakers. In a narrow pane they stand above their lines. */
export const COLUMN = "pl-34 @max-[460px]:pl-2";

const QUIET = "rounded-(--radius-control) transition-colors duration-120 hover:bg-hover active:bg-press";

// Lines

function speakerView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const { studio } = visual;
    const attrs = () => props.node.attrs as { [name: string]: Json };
    const card = () => characterOf(studio, text(attrs()["speaker"]));
    const shown = () => text(attrs()["display_as"]) || text(attrs()["speaker"]) || "Nobody";
    const expression = () => text(attrs()["expression"]).replaceAll("_", " ");
    const label = () => [shown(), text(attrs()["expression"]), attrs()["voice"] ? "voiced" : ""].filter(Boolean).join(", ");
    return (
      <FormBeside
        visual={visual}
        at={() => props.getPos()}
        label={`Speaker: ${label()}`}
        class={`h-7 w-full flex-row items-center gap-2 px-2 ${QUIET} ${RING}`}
        onPress={() => {
          visual.attend(props.getPos());
          visual.editor.focus();
        }}
      >
        <View
          class={`size-2.5 shrink-0 rounded-full ${card() ? "" : "border border-warning"}`}
          style={card() ? { backgroundColor: card()!.theme_color } : undefined}
        />
        <Text class="max-w-24 shrink-0 truncate text-body font-semibold text-foreground">{shown()}</Text>
        <Text class="min-w-0 shrink truncate text-note text-faint">{expression()}</Text>
        <If when={attrs()["voice"]}>
          <Icon name="sound" size="sm" class="tint-faint" />
        </If>
      </FormBeside>
    );
  };
}

// Directives: in a row with their neighbors, or on a line of their own where they lead the story

function directiveView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const source = () => text((props.node.attrs as { [name: string]: Json })["source"]);
    return (
      <If when={inRow(source())} else={<Lead visual={visual} host={props} source={source()} />}>
        <ChipRow visual={visual} host={props} class={`py-1 ${COLUMN}`} />
      </If>
    );
  };
}

/** A directive that leads the story somewhere, as a sentence. */
function Lead(props: { visual: Visual; host: RichNodeViewProps; source: string }): JSX.Element {
  const { visual, host } = props;
  const name = () => directiveName(props.source);
  const branch = () => ["if", "elif", "else", "endif"].includes(name());
  const look = computed(() => glance(visual.studio, props.source));
  /** What the label gives back that is called here goes there. */
  const kept = () => {
    const card = readCard(props.source);
    return typeof card === "string" ? null : (card.fields.find(({ key }) => key === "bind")?.value ?? null);
  };
  const said = () => {
    if (look().wrong && !["jump", "call"].includes(name())) return look().words;
    switch (name()) {
      case "if":
        return `If ${look().words}`;
      case "elif":
        return `Or else, if ${look().words}`;
      case "else":
        return "Otherwise";
      case "endif":
        return "End";
      case "jump":
        return look().wrong ? `Goes on at “${look().words}”, which is not there` : `Goes on at “${look().words}”`;
      case "call": {
        if (look().wrong) return `Plays “${look().words}”, which is not there`;
        return `Plays “${look().words}”, and comes back${kept() === null ? "" : ` with ${kept()}`}`;
      }
      case "ending":
        return `Ending: ${look().words}`;
      default:
        return `Goes ${look().words}${look().words === "back" ? ": to the call, or to the title screen" : ""}`;
    }
  };
  const at = () => host.getPos() ?? null;
  const selected = () => visual.picked() !== null && visual.picked() === at();
  const tone = () => {
    if (look().wrong) return "text-destructive";
    return name() === "endif" ? "text-faint" : branch() ? "font-medium text-muted-foreground" : "text-foreground";
  };
  return (
    <View class={branch() ? "py-0.5 pl-1.5" : `py-1 ${COLUMN}`}>
      <ContextMenu commands={at() === null ? [] : commandsOf(visual, at()!)}>
        <FormBeside
          visual={visual}
          at={at}
          label={said()}
          selected={selected()}
          class={`max-w-full flex-row items-center gap-2 self-start rounded-(--radius-control) border px-2 transition-colors duration-120 ${RING} ${name() === "endif" ? "h-6" : "h-7"} ${selected() ? "border-accent bg-chosen" : "border-transparent hover:bg-hover active:bg-press"}`}
        >
          <If when={name() !== "endif"}>
            <Icon
              name={sourceIcon(props.source)}
              size="sm"
              class={look().wrong ? "tint-destructive" : name() === "ending" ? "tint-success" : selected() ? "tint-accent" : "tint-muted-foreground"}
            />
          </If>
          <Text class={`truncate shrink ${branch() ? "text-note" : "text-body"} ${tone()}`}>{said()}</Text>
          <If when={!branch()}>
            <Tooltip label={wordsOf(props.source)} />
          </If>
        </FormBeside>
      </ContextMenu>
    </View>
  );
}

// The scene and its parts

function headerView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const raw = () => text((props.node.attrs as { [name: string]: Json })["raw"]);
    const title = () => headerValue(raw(), "title") || visual.studio.sceneInfo()?.title || "Untitled";
    return (
      <FormBeside
        visual={visual}
        at={() => props.getPos()}
        label={`Scene: ${title()}`}
        class={`-mx-2 rounded-(--radius-control) px-2 py-1 transition-colors duration-120 hover:bg-hover active:bg-press ${RING} ${props.selected ? "bg-chosen" : ""}`}
      >
        <Text class="text-title font-semibold text-pretty text-foreground">{title()}</Text>
        <Text class="text-note text-faint">{headerValue(raw(), "id")}</Text>
      </FormBeside>
    );
  };
}

function labelView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const attrs = () => props.node.attrs as { [name: string]: Json };
    const id = () => text(attrs()["label"]);
    const title = () => text(attrs()["title"]);
    const info = () => visual.studio.sceneInfo()?.labels.find((label) => label.id === id());
    return (
      <FormBeside
        visual={visual}
        at={() => props.getPos()}
        label={`Label ${id()}${title() ? `: ${title()}` : ""}`}
        class={`-mx-2 mt-5 flex-row items-baseline gap-2 border-b border-border px-2 pb-1.5 transition-colors duration-120 hover:bg-hover active:bg-press ${RING} ${props.selected ? "bg-chosen" : ""}`}
      >
        <Text class="shrink text-heading font-semibold text-foreground">{title() || id()}</Text>
        <If when={title() !== ""}>
          <Text class="text-note text-faint">{`#${id()}`}</Text>
        </If>
        <View class="flex-1" />
        <If when={info() && !info()!.reachable}>
          <Text class="text-note text-warning">nothing leads here</Text>
        </If>
      </FormBeside>
    );
  };
}

// Choices

function effectView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const attrs = () => props.node.attrs as { [name: string]: Json };
    const actions = () => actionsOf(text(attrs()["actions"]));
    const others = () => actions().filter((action) => !LEADS.includes(directiveName(action)));
    const target = () => {
      const to = actions().find((action) => LEADS.includes(directiveName(action)));
      if (to === undefined) return null;
      if (directiveName(to) === "return") return { title: `goes ${glance(visual.studio, to).words}`, known: true };
      return labelTitle(visual.studio, to.replace(/^@jump\s*/, ""));
    };
    const leads = () => {
      const to = target();
      if (to === null) return "goes on below";
      return to.known ? to.title : `“${to.title}” is not there`;
    };
    const taken = () => visual.takenAfter(props.getPos() ?? null);
    const conditions = () =>
      [
        { key: "condition", words: "only if" },
        { key: "disabled_if", words: "off if" },
      ].filter(({ key }) => text(attrs()[key]) !== "");
    const said = () =>
      [
        target() === null || leads().startsWith("goes ") ? leads() : `leads to ${leads()}`,
        taken() !== null && `taken after ${taken()}`,
        ...others().map((action) => glance(visual.studio, action).words),
        ...conditions().map(({ key, words }) => `${words} ${conditionWords(text(attrs()[key]))}`),
      ].filter(Boolean).join(", ");
    const at = () => props.getPos();
    return (
      <View class="flex-row items-start gap-1">
        <ContextMenu
          class="flex-1"
          commands={[
            { label: "Change it", icon: "panel", keys: "mod+enter", run: () => (visual.chooseOption(at()), visual.openCurrent()) },
            { label: "Option below", icon: "plus", keys: "enter", run: () => visual.addOption(at()!) },
            null,
            { label: "Move up", keys: "alt+up", run: () => (visual.chooseOption(at()), visual.move(false)) },
            { label: "Move down", keys: "alt+down", run: () => (visual.chooseOption(at()), visual.move(true)) },
            null,
            { label: "Remove", icon: "trash", danger: true, run: () => visual.removeOption(at()!) },
          ]}
        >
          <FormBeside
            visual={visual}
            at={at}
            label={`What the option does: ${said()}`}
            class={`min-h-7 flex-row flex-wrap items-center gap-1.5 px-1 py-0.5 ${QUIET} ${RING}`}
            onPress={() => visual.chooseOption(at())}
          >
            <View class="h-6 max-w-72 flex-row items-center gap-1.5 pr-1">
              <Icon name="jump" size="sm" class={target() === null ? "tint-faint" : target()!.known ? "tint-accent" : "tint-destructive"} />
              <Text
                class={`truncate shrink text-note ${target() === null ? "text-faint" : target()!.known ? "font-medium text-foreground" : "text-destructive"}`}
              >
                {leads()}
              </Text>
            </View>
            <If when={taken()}>
              {(time) => (
                <View class="h-6 flex-row items-center gap-1.5 rounded-(--radius-control) bg-muted px-2">
                  <Icon name="clock" size="sm" class="tint-faint" />
                  <Text class="text-note text-muted-foreground">{`taken after ${time()}`}</Text>
                  <Tooltip label="Unless the player chooses before" />
                </View>
              )}
            </If>
            <Each of={others()} key={(_, index) => index}>
              {(action) => <Fact studio={visual.studio} source={action()} />}
            </Each>
            <Each of={conditions()} key={({ key }) => key}>
              {(condition) => (
                <View class="h-6 max-w-full flex-row items-center gap-1.5 rounded-(--radius-control) bg-muted px-2">
                  <Icon name="branch" size="sm" class="tint-faint" />
                  <Text class="truncate shrink text-note text-muted-foreground">
                    {`${condition().words} ${conditionWords(text(attrs()[condition().key]))}`}
                  </Text>
                </View>
              )}
            </Each>
          </FormBeside>
        </ContextMenu>
        <If when={visual.isLastOption(at())}>
          <Base
            accessibilityLabel="Add an option"
            onPress={() => visual.addOption(at()!)}
            class={`h-7 flex-row items-center gap-1 px-2 ${QUIET} ${RING}`}
          >
            <Icon name="plus" size="sm" class="tint-faint" />
            <Text class="text-note text-muted-foreground">Option</Text>
          </Base>
        </If>
      </View>
    );
  };
}

// Tags within a line

interface TagFormProps {
  visual: Visual;
  node: RichNodeViewProps;
  label: string;
  face: JSX.Element;
  class: string;
  children: JSX.Element;
}

/** A tag, and its form beside it. */
function TagForm(props: TagFormProps): JSX.Element {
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
        <View role="button" accessibilityLabel={props.label} class={`${RING} ${props.class}`}>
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

const TAG_ICONS: [RegExp, IconName][] = [
  [/^\{w/, "clock"],
  [/^\{nw/, "next"],
  [/^\{do/, "effect"],
  [/^\{term:/, "book"],
  [/^<!--/, "comment"],
];

function tagText(studio: Studio, source: string): string {
  const inside = source.replace(/^\{\{?|\}?\}$/g, "").trim();
  if (inside === "w") return "press";
  if (inside === "nw") return "goes on";
  if (inside.startsWith("w=")) return `${inside.slice(2)}s`;
  if (inside.startsWith("do:")) return actionsOf(inside.slice(3).trim()).map((action) => glance(studio, action).words).join(", ");
  if (inside.startsWith("term:")) return termOf(source).words;
  if (inside.startsWith("ruby:")) return inside.slice(5).replace("|", " · ");
  if (source.startsWith("<!--")) return source.slice(4, -3).trim();
  return inside;
}

/** What a `{term:key|words}` says. */
function termOf(source: string): { key: string; words: string } {
  const [key = "", ...words] = source.replace(/^\{term:|\}$/g, "").split("|");
  return { key, words: words.join("|") || key };
}

/** Words that the glossary explains: which ones, and with what. */
function TermForm(props: { studio: Studio; source: string; problem: string | null; onChange: (source: string) => void }): JSX.Element {
  const { studio } = props;
  const term = () => termOf(props.source);
  const entry = () => studio.snapshot().glossary.find(({ key }) => key === term().key);
  return (
    <>
      <Field label="Words" problem={props.problem}>
        <TextInput label="Words" value={term().words} onChange={(words) => props.onChange(termTag(term().key, words.trim()))} />
      </Field>
      <Field label="Explained by" hint={entry()?.excerpt || undefined} problem={entry() ? null : "The glossary has no such entry"}>
        <Select
          label="Explained by"
          searchable
          options={studio.snapshot().glossary.map(({ key, title }) => ({ value: key, title }))}
          value={term().key}
          onChange={(key) => key !== null && props.onChange(termTag(key, term().words))}
        />
      </Field>
    </>
  );
}

function tagView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const source = () => text((props.node.attrs as { [name: string]: Json })["source"]);
    const icon = () => TAG_ICONS.find(([form]) => form.test(source()))?.[1];
    const problem = signal<string | null>(null);
    const write = (next: string) => {
      const known = readTag(next.trim()) !== null;
      problem.set(known ? null : "This is no tag");
      if (known) props.updateAttributes({ source: next.trim() });
    };
    const staged = untracked(source).startsWith("{do:");
    const explained = untracked(source).startsWith("{term:");
    // What is read has a ground, like a word; what only happens there is as light as a note in the margin.
    const ground = () => (props.selected ? "bg-accent/20 px-1.5" : /^\{(\{|ruby:|term:)/.test(source()) ? "bg-muted px-1.5 hover:bg-press" : "px-0.5 hover:bg-hover");
    return (
      <TagForm
        visual={visual}
        node={props}
        label={`Tag ${source()}`}
        class={`h-5 max-w-72 flex-row items-center gap-1 rounded-(--radius-control) transition-colors duration-120 ${ground()}`}
        face={
          <>
            <If when={icon()}>{(sign) => <Icon name={sign()} size="sm" class="tint-faint" />}</If>
            {/* NSH leaves a text inside a line empty once its color changed out of sight: it is made anew when it is seen. */}
            <If when={visual.shown()}>
              <Text class="truncate shrink text-note text-muted-foreground">{tagText(visual.studio, source())}</Text>
            </If>
          </>
        }
      >
        <If when={explained}>
          <TermForm studio={visual.studio} source={source()} problem={problem()} onChange={write} />
        </If>
        <If when={!staged && !explained}>
          <Field label="Tag" problem={problem()}>
            <TextInput label="Tag" mono value={source()} onChange={write} />
          </Field>
        </If>
        <If when={staged}>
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
      </TagForm>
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
