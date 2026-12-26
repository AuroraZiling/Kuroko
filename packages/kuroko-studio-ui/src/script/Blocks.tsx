// How the nodes of the visual editor look. The functions that make their views are no components: a capital letter
// would make `nsh run` treat them as such.

import { cleanup, computed, type JSX, type Signal, signal, Text, untracked, View } from "nsh";
import type { RichNodeViewProps } from "nsh/base";

import { fileOf } from "../library/hearing";
import { type Item, spaced } from "../library/items";
import { Listen } from "../library/Listen";
import { actionsOf } from "../native/script";
import type { Json } from "../native/types";
import type { Studio } from "../studio";
import { ContextMenu, Field, Icon, type IconName, Popover, RING, Select, TextInput, Tooltip } from "../ui";
import { listed, phrases } from "../wording";
import { t } from "../words";
import { Actions, LINE_ACTIONS } from "./Actions";
import { ChipRow, Fact } from "./Chips";
import { commandsOf } from "./commands";
import { conditionWords } from "./conditions";
import { directiveName, inRow, LEADS, readCard, sourceIcon, wordsOf } from "./directives";
import { FormBeside } from "./FormBeside";
import { characterOf, glance, labelTitle } from "./glance";
import { headerValue } from "./header";
import { Refers } from "./Reference";
import type { Views, Visual } from "./visual";
import { readTag, termTag } from "./visual";

const text = (value: unknown): string => (typeof value === "string" ? value : "");

/** Where the words of every block start, but for those that stand beside a speaker. */
export const COLUMN = "pl-2";

const QUIET = "rounded-(--radius-control) transition-colors duration-120 hover:bg-hover active:bg-press";

// Lines

function speakerView(visual: Visual) {
  return (props: RichNodeViewProps): JSX.Element => {
    const { studio } = visual;
    const attrs = () => props.node.attrs as { [name: string]: Json };
    const card = () => characterOf(studio, text(attrs()["speaker"]));
    const shown = () => text(attrs()["display_as"]) || text(attrs()["speaker"]) || t("Nobody");
    const expression = () => text(attrs()["expression"]).replaceAll("_", " ");
    const label = () => phrases([shown(), text(attrs()["expression"]), Boolean(attrs()["voice"]) && t("voiced")]);
    const voice = (): Item => ({ kind: "voice", key: text(attrs()["voice"]) });
    return (
      <View class="w-full flex-row items-center">
        <Refers
          visual={visual}
          at={() => props.getPos()}
          about={() => ({ kind: "person", name: text(attrs()["speaker"]) })}
          words={() => text(attrs()["speaker"])}
          class="min-w-0 flex-1"
        >
          <FormBeside
            visual={visual}
            at={() => props.getPos()}
            label={t("Speaker: %{label}", { label: label() })}
            class={`h-7 min-w-0 flex-row items-center gap-2 px-2 ${QUIET} ${RING}`}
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
          </FormBeside>
        </Refers>
        <If when={attrs()["voice"]}>
          <If
            when={fileOf(studio, voice()) !== null}
            else={
              <View class="size-7 items-center justify-center" accessibilityLabel={t("%{name}, no file yet", { name: spaced(voice().key) })}>
                <Icon name="sound" size="sm" class="tint-warning" />
                <Tooltip label={t("%{name}, no file yet", { name: spaced(voice().key) })} />
              </View>
            }
          >
            <Listen studio={studio} item={voice()} sign="sound" />
          </If>
        </If>
      </View>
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
        return t("If %{words}", { words: look().words });
      case "elif":
        return t("Or else, if %{words}", { words: look().words });
      case "else":
        return t("Otherwise");
      case "endif":
        return t("End if");
      case "jump":
        return look().wrong ? t("Goes on at “%{words}”, which is not there", { words: look().words }) : t("Goes on at “%{words}”", { words: look().words });
      case "call": {
        if (look().wrong) return t("Plays “%{words}”, which is not there", { words: look().words });
        return kept() === null ? t("Plays “%{words}”, and comes back", { words: look().words }) : t("Plays “%{words}”, and comes back with %{kept}", { words: look().words, kept: kept()! });
      }
      case "ending":
        return t("Ending: %{words}", { words: look().words });
      default:
        return look().words === t("back") ? t("Goes back: to the call, or to the title screen") : t("Goes %{words}", { words: look().words });
    }
  };
  const at = () => host.getPos() ?? null;
  /** The condition that is over here. */
  const over = () => {
    const opened = name() === "endif" ? visual.endOf(at()) : null;
    return opened === null ? null : glance(visual.studio, opened).words;
  };
  const selected = () => visual.picked() !== null && visual.picked() === at();
  const tone = () => {
    if (look().wrong) return "text-destructive";
    return name() === "endif" ? "text-faint" : branch() ? "font-medium text-muted-foreground" : "text-foreground";
  };
  return (
    <View class={branch() ? "-ml-px py-0.5" : `py-1 ${COLUMN}`}>
      <ContextMenu commands={at() === null ? [] : commandsOf(visual, at()!)}>
        <FormBeside
          visual={visual}
          at={at}
          label={over() === null ? said() : t("End if: %{words}", { words: over()! })}
          selected={selected()}
          class={`max-w-full flex-row items-center gap-2 self-start rounded-(--radius-control) border px-2 transition-colors duration-120 ${RING} ${name() === "endif" ? "h-6" : "h-7"} ${selected() ? "border-accent bg-chosen" : "border-transparent hover:bg-hover active:bg-press"}`}
        >
          <If when={name() !== "endif"} else={<View class="-mt-2.5 mr-0.5 ml-[7px] h-3 w-2 rounded-bl-md border-b-2 border-l-2 border-input" />}>
            <Icon
              name={sourceIcon(props.source)}
              size="sm"
              class={look().wrong ? "tint-destructive" : name() === "ending" ? "tint-success" : selected() ? "tint-accent" : "tint-muted-foreground"}
            />
          </If>
          <Text class={`truncate ${over() === null ? "shrink" : "shrink-0"} ${branch() ? "text-note" : "text-body"} ${tone()}`}>{said()}</Text>
          <If when={over()}>{(words) => <Text class="min-w-0 shrink truncate text-note text-faint">{words()}</Text>}</If>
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
    const title = () => headerValue(raw(), "title") || visual.studio.sceneInfo()?.title || t("Untitled");
    return (
      <FormBeside
        visual={visual}
        at={() => props.getPos()}
        label={t("Scene: %{title}", { title: title() })}
        class={`-mx-2 h-7 max-w-full flex-row items-center gap-1.5 self-start rounded-(--radius-control) px-2 transition-colors duration-120 hover:bg-hover active:bg-press ${RING} ${props.selected ? "bg-chosen" : ""}`}
      >
        {/* The bar above the page has its title. */}
        <Icon name="scene" size="xs" class="tint-faint" />
        <Text class="shrink truncate text-note text-faint">{headerValue(raw(), "id")}</Text>
        <Tooltip label={t("The scene's title and what jumps call it")} />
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
    /** Nothing stands between it and the top of the page. */
    const first = () => visual.studio.sceneInfo()?.labels[0]?.id === id();
    return (
      <FormBeside
        visual={visual}
        at={() => props.getPos()}
        label={title() ? t("Label %{id}: %{title}", { id: id(), title: title() }) : t("Label %{id}", { id: id() })}
        class={`-mx-2 ${first() ? "mt-1" : "mt-5"} flex-row items-baseline gap-2 border-b border-border px-2 pb-1.5 transition-colors duration-120 hover:bg-hover active:bg-press ${RING} ${props.selected ? "bg-chosen" : ""}`}
      >
        <Text class="shrink text-heading font-semibold text-foreground">{title() || id()}</Text>
        <If when={title() !== ""}>
          <Text class="text-note text-faint">{`#${id()}`}</Text>
        </If>
        <View class="flex-1" />
        <If when={info() && !info()!.reachable}>
          <Text class="text-note text-warning">{t("nothing leads here")}</Text>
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
      if (directiveName(to) === "return") return { title: t("goes %{words}", { words: glance(visual.studio, to).words }), known: true, goes: true };
      return { ...labelTitle(visual.studio, to.replace(/^@jump\s*/, "")), goes: false };
    };
    const leads = () => {
      const to = target();
      if (to === null) return t("goes on below");
      return to.known ? to.title : t("“%{title}” is not there", { title: to.title });
    };
    const taken = () => visual.takenAfter(props.getPos() ?? null);
    const conditions = () =>
      [
        { key: "condition", words: t("only if") },
        { key: "disabled_if", words: t("off if") },
      ].filter(({ key }) => text(attrs()[key]) !== "");
    const said = () =>
      phrases([
        target() === null || target()!.goes ? leads() : t("leads to %{leads}", { leads: leads() }),
        taken() !== null && t("taken after %{taken}", { taken: taken()! }),
        ...others().map((action) => glance(visual.studio, action).words),
        ...conditions().map(({ key, words }) => `${words} ${conditionWords(text(attrs()[key]))}`),
      ]);
    const at = () => props.getPos();
    return (
      <View>
        <ContextMenu
          commands={[
            { label: t("Change it"), icon: "panel", keys: "mod+enter", run: () => (visual.chooseOption(at()), visual.openCurrent()) },
            { label: t("Option below"), icon: "plus", keys: "enter", run: () => visual.addOption(at()!) },
            null,
            { label: t("Move up"), keys: "alt+up", run: () => (visual.chooseOption(at()), visual.move(false)) },
            { label: t("Move down"), keys: "alt+down", run: () => (visual.chooseOption(at()), visual.move(true)) },
            null,
            { label: t("Remove"), icon: "trash", danger: true, run: () => visual.removeOption(at()!) },
          ]}
        >
          <FormBeside
            visual={visual}
            at={at}
            label={t("What the option does: %{said}", { said: said() })}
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
                  <Text class="text-note text-muted-foreground">{t("taken after %{time}", { time: time() })}</Text>
                  <Tooltip label={t("Unless the player chooses before")} />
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
  /** Whether the form is there, for whoever else asks. */
  open?: Signal<boolean>;
  children: JSX.Element;
}

/** A tag, and its form beside it. */
function TagForm(props: TagFormProps): JSX.Element {
  const open: Signal<boolean> = props.open ?? signal(false);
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
  if (inside === "w") return t("press");
  if (inside === "nw") return t("goes on");
  if (inside.startsWith("w=")) return `${inside.slice(2)}s`;
  if (inside.startsWith("do:")) return listed(actionsOf(inside.slice(3).trim()).map((action) => glance(studio, action).words));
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
      <Field label={t("Words")} problem={props.problem}>
        <TextInput label={t("Words")} value={term().words} onChange={(words) => props.onChange(termTag(term().key, words.trim()))} />
      </Field>
      <Field label={t("Explained by")} hint={entry()?.excerpt || undefined} problem={entry() ? null : t("The glossary has no such entry")}>
        <Select
          label={t("Explained by")}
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
      problem.set(known ? null : t("This is no tag"));
      if (known) props.updateAttributes({ source: next.trim() });
    };
    const staged = untracked(source).startsWith("{do:");
    const explained = untracked(source).startsWith("{term:");
    /** It is a word of the line, and not only something that happens there. */
    const read = () => /^\{(\{|ruby:|term:)/.test(source());
    // A word has a ground close around it, and stands as near to the others as they do. What only happens there is as light
    // as a note in the margin, with room behind it: the script has its space before the tag, and none after.
    const ground = () =>
      `${read() ? "mx-0.5 px-1" : "mr-1 px-1"} ${props.selected ? "bg-accent/20" : read() ? "bg-muted hover:bg-press" : "hover:bg-hover"}`;
    const forming = signal(false);
    const tag = () => (
      <TagForm
        visual={visual}
        open={forming}
        node={props}
        label={t("Tag %{source}", { source: source() })}
        class={`h-5 max-w-72 flex-row items-center gap-1 rounded-(--radius-control) transition-colors duration-120 ${ground()}`}
        face={
          <>
            <If when={icon()}>{(sign) => <Icon name={sign()} size="sm" class="tint-faint" />}</If>
            {/* NSH leaves a text inside a line empty once its color changed out of sight: it is made anew when it is seen. */}
            <If when={visual.shown()}>
              <Text class={`truncate shrink text-note ${read() ? "text-foreground" : "text-muted-foreground"}`}>{tagText(visual.studio, source())}</Text>
            </If>
          </>
        }
      >
        <If when={explained}>
          <TermForm studio={visual.studio} source={source()} problem={problem()} onChange={write} />
        </If>
        <If when={!staged && !explained}>
          <Field label={t("Tag")} problem={problem()}>
            <TextInput label={t("Tag")} mono value={source()} onChange={write} />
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
    if (!explained) return tag();
    return (
      <Refers visual={visual} at={() => props.getPos()} about={() => ({ kind: "term", key: termOf(source()).key })} words={() => termOf(source()).words} busy={forming}>
        {tag()}
      </Refers>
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
