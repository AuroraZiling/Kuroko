import { type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Flow, Part, Way } from "../native/types";
import { whenWords } from "../script/conditions";
import { changeWords } from "../script/glance";
import { Button, counted, Icon, IconButton, RING } from "../ui";
import { phrases } from "../wording";
import { t } from "../words";
import { missingFrom, partMark, TONES } from "./Card";

export interface RouteProps {
  flow: Flow;
  part: Part;
  /** The number that a way out of it has on the map; `null` where it has none. */
  numbered: (way: Way) => number | null;
  /** Shows a way on the map while the pointer or the keyboard is on it. */
  onPoint: (way: Way | null) => void;
  onGo: (part: Part) => void;
  onWay: (way: Way) => void;
  onOpen: () => void;
  onPlay: () => void;
  /** Makes one card of its scene, or shows the parts of it again. */
  onFold: () => void;
  onClose: () => void;
}

/** What a way does, in words: `trust.iwao +1`. */
function doing(effect: string): string {
  const [, name, op, value] = /^([\w.]+) ([-+*/%]?=) (.+)$/s.exec(effect) ?? [];
  return name === undefined ? effect : changeWords(name, op!, value!);
}

/** Several parts of a scene that is one card may go on in the same way: it is told once. */
function distinct(ways: readonly Way[]): Way[] {
  const said = ({ from, to, target, kind, option, conditions, effects }: Way) => JSON.stringify([from, to ?? target, kind === "call", option, conditions, effects]);
  return [...new Map(ways.map((way) => [said(way), way])).values()];
}

/** A part from near: how the story comes to it, and where it goes on, with what is chosen, asked and set on the way. */
export function Route(props: RouteProps): JSX.Element {
  const index = () => props.flow.parts.indexOf(props.part);
  const out = () => distinct(props.flow.ways.filter((way) => way.from === index()));
  const into = () => distinct(props.flow.ways.filter((way) => way.to === index() && way.from !== index()));
  /** What is wrong with it. */
  const mark = () => {
    const mark = partMark(props.part, missingFrom(props.flow, index()));
    return mark?.tone === "end" ? null : mark;
  };
  const folded = () => props.part.folds > 0;
  // It comes in from its side.
  const arrived = signal(false);
  requestAnimationFrame(() => arrived.set(true));
  return (
    <View
      role="group"
      accessibilityLabel={t("The way through %{title}", { title: props.part.title })}
      testID="route"
      class={`max-h-full w-76 shrink overflow-hidden rounded-(--radius-popup) border border-border bg-popover shadow-md transition duration-180 ease-out motion-reduce:duration-0 ${arrived() ? "" : "translate-x-2 opacity-0"}`}
    >
      <View class="flex-row items-start gap-2 pt-3 pr-2 pl-4">
        <View class="min-w-0 flex-1 gap-0.5">
          <Text role="header" class="text-body font-semibold text-popover-foreground">{props.part.title}</Text>
          <Text class="truncate text-note text-faint">
            {[folded() ? counted(props.part.folds, "part") : props.part.scene, counted(props.part.beats, "line")].join(" · ")}
          </Text>
        </View>
        <IconButton icon="close" size="sm" label={t("Close")} keys="escape" onPress={props.onClose} />
      </View>
      <Scroll class="shrink">
        <View class="gap-4 px-4 pt-2.5 pb-3">
          <Each of={props.part.endings} key={(title) => title}>
            {(title) => (
              <View class="flex-row items-center gap-1.5">
                <Icon name="flag" size="sm" class="tint-success" />
                <Text class="flex-1 text-note text-popover-foreground">{t("Ending: %{words}", { words: title() })}</Text>
              </View>
            )}
          </Each>
          <If when={mark()}>
            {(mark) => (
              <View class="flex-row items-center gap-1.5">
                <Icon name={TONES[mark().tone].icon} size="sm" class={TONES[mark().tone].tint} />
                <Text class={`flex-1 text-note ${TONES[mark().tone].text}`}>{mark().words}</Text>
              </View>
            )}
          </If>
          <If when={out().length > 0}>
            <Ways title={t("Goes on to")}>
              <Each of={out()} key={(way) => `${way.line} ${way.option ?? ""} ${way.target}`}>
                {(way) => (
                  <Way
                    way={way()}
                    number={props.numbered(way())}
                    leads={way().to === null ? null : props.flow.parts[way().to!]!.title}
                    onPoint={(on) => props.onPoint(on ? way() : null)}
                    onPress={() => (way().to === null ? props.onWay(way()) : props.onGo(props.flow.parts[way().to!]!))}
                  />
                )}
              </Each>
            </Ways>
          </If>
          <If when={into().length > 0}>
            <Ways title={t("Comes from")}>
              <Each of={into()} key={(way) => `${way.from} ${way.line} ${way.option ?? ""}`}>
                {(way) => (
                  <Way
                    way={way()}
                    number={null}
                    comes={props.flow.parts[way().from]!.title}
                    leads={null}
                    onPoint={(on) => props.onPoint(on ? way() : null)}
                    onPress={() => props.onGo(props.flow.parts[way().from]!)}
                  />
                )}
              </Each>
            </Ways>
          </If>
        </View>
      </Scroll>
      <View class="flex-row items-center gap-1.5 border-t border-border px-3 py-2.5">
        <Button size="sm" icon="scene" onPress={props.onOpen}>{t("Edit in Write")}</Button>
        <Button size="sm" icon="play" disabled={props.part.beats === 0} onPress={props.onPlay}>{t("Play")}</Button>
        <View class="flex-1" />
        <IconButton size="sm" icon="layers" placement="top" pressed={folded()} label={folded() ? t("Show the parts of this scene") : t("Show this scene as one card")} onPress={props.onFold} />
      </View>
    </View>
  );
}

function Ways(props: { title: string; children: JSX.Element }): JSX.Element {
  return (
    <View role="group" accessibilityLabel={props.title}>
      <Text class="pb-1 text-note font-medium text-muted-foreground">{props.title}</Text>
      <View class="-mx-2">{props.children}</View>
    </View>
  );
}

interface WayProps {
  way: Way;
  number: number | null;
  /** The part it leads to; `null` for a way that comes from `comes`, or that leads nowhere. */
  leads: string | null;
  comes?: string;
  onPoint: (on: boolean) => void;
  onPress: () => void;
}

/** One way: what is chosen for it, what has to be true, what it sets, and the part at its other end. */
function Way(props: WayProps): JSX.Element {
  const end = () => props.comes ?? props.leads;
  const lost = () => end() === null;
  /** What is chosen, or how the story comes to go there. */
  const words = () => props.way.option ?? (props.way.kind === "call" ? t("Tells it, and comes back") : null);
  const conditions = () => props.way.conditions.map(whenWords);
  const effects = () => props.way.effects.map(doing);
  const label = () =>
    phrases([
      props.number !== null && `${props.number}`,
      props.comes && t("from %{title}", { title: props.comes }),
      words(),
      ...conditions(),
      ...effects(),
      props.leads && t("leads to %{title}", { title: props.leads }),
      lost() && t("%{missing} is missing", { missing: props.way.target }),
    ]);
  return (
    <Base
      accessibilityLabel={label()}
      onPress={props.onPress}
      onMouseEnter={() => props.onPoint(true)}
      onMouseLeave={() => props.onPoint(false)}
      onFocusIn={() => props.onPoint(true)}
      onFocusOut={() => props.onPoint(false)}
      class={`flex-row gap-2 rounded-(--radius-control) px-2 py-1.5 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
    >
      <If when={props.number}>{(number) => <Badge number={number()} />}</If>
      <View class="min-w-0 flex-1 gap-0.5">
        <If when={words()}>{(words) => <Text class="text-body text-pretty text-popover-foreground">{words()}</Text>}</If>
        <Each of={conditions()} key={(words) => words}>
          {(words) => <Fact icon="branch" words={words()} />}
        </Each>
        <Each of={effects()} key={(words) => words}>
          {(words) => <Fact icon="variable" words={words()} />}
        </Each>
        <View class="flex-row items-center gap-1.5">
          <Icon name={lost() ? "warning" : props.comes ? "previous" : "next"} size="xs" class={lost() ? "tint-destructive" : "tint-faint"} />
          <Text class={`min-w-0 flex-1 truncate ${words() === null ? "text-body" : "text-note"} ${lost() ? "text-destructive" : "text-muted-foreground"}`}>
            {end() ?? t("%{missing} is missing", { missing: props.way.target })}
          </Text>
        </View>
      </View>
    </Base>
  );
}

function Fact(props: { icon: "branch" | "variable"; words: string }): JSX.Element {
  return (
    <View class="flex-row items-start gap-1.5">
      <View class="h-4.5 justify-center">
        <Icon name={props.icon} size="xs" class={props.icon === "branch" ? "tint-accent" : "tint-faint"} />
      </View>
      <Text class="min-w-0 flex-1 text-note text-pretty text-muted-foreground">{props.words}</Text>
    </View>
  );
}

/** The number of a way, beside its words and on its line. */
export function Badge(props: { number: number }): JSX.Element {
  return (
    <View class="size-5 items-center justify-center rounded-full bg-accent">
      <Text class="text-note font-semibold text-accent-foreground tabular-nums">{props.number}</Text>
    </View>
  );
}
