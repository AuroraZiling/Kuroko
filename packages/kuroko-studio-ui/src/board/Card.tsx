import { type AnimatedNode, type AnimatedValue, Image, type JSX, type KeyEvent, Text, View, type ViewRef } from "nsh";
import type { Point, Shift } from "kuroko-player-ui";

import type { Flow, Opening, Part, Picture } from "../native/types";
import type { Studio } from "../studio";
import { type Commands, ContextMenu, counted, Icon, type IconName, RING, Tooltip } from "../ui";
import { listed, phrases } from "../wording";
import { t } from "../words";

/** What is wrong with a part, or how the story ends there. */
export function partMark(part: Part, missing: readonly string[]): { words: string; tone: "bad" | "odd" | "end" } | null {
  if (missing.length > 0) return { words: t("%{missing} is missing", { missing: missing[0] }), tone: "bad" };
  if (!part.reachable) return { words: t("Nothing leads here"), tone: "odd" };
  if (part.dead_end) return { words: t("The story stops here"), tone: "odd" };
  if (part.endings.length === 0) return null;
  return { words: part.endings.length === 1 ? part.endings[0]! : counted(part.endings.length, "ending"), tone: "end" };
}

/** What a part leads to that is not there. */
export function missingFrom(flow: Flow, part: number): string[] {
  const [scene] = flow.parts[part]!.id.split("#");
  const gone = flow.ways.filter((way) => way.from === part && way.to === null);
  return gone.map(({ target }) => (target.startsWith(`${scene}#`) ? target.slice(scene!.length) : target));
}

export const TONES = {
  start: { icon: "play", tint: "tint-accent", text: "text-foreground", border: "border-border" },
  bad: { icon: "warning", tint: "tint-destructive", text: "text-destructive", border: "border-destructive/60" },
  odd: { icon: "warning", tint: "tint-warning", text: "text-warning", border: "border-warning/60" },
  end: { icon: "flag", tint: "tint-success", text: "text-foreground", border: "border-border" },
} as const satisfies { [tone: string]: { icon: IconName; tint: string; text: string; border: string } };

export interface CardProps {
  studio: Studio;
  part: Part;
  flow: Flow;
  missing: readonly string[];
  origin: Point;
  /** So far away that small text cannot be read. */
  far: boolean;
  chosen: boolean;
  /** It is not among those that are looked for. */
  dim: boolean;
  held: boolean;
  shift: Shift | undefined;
  drag: { x: AnimatedValue; y: AnimatedValue };
  ref: (card: ViewRef) => void;
  onHold: () => void;
  onPut: (by: Point) => void;
  onChoose: () => void;
  onPress: () => void;
  onOpen: () => void;
  onPlay: () => void;
  onGo: (part: string) => void;
  /** Makes one card of its scene, or shows the parts of it again. */
  onFold: () => void;
  onKey: (event: KeyEvent) => void;
}

/** A part of the story: what is seen as it begins, and the first that is said. */
export function Card(props: CardProps): JSX.Element {
  const mark = () => partMark(props.part, props.missing);
  const next = () => {
    const from = props.flow.parts.indexOf(props.part);
    const to = props.flow.ways.filter((way) => way.from === from && way.to !== null).map((way) => props.flow.parts[way.to!]!);
    return [...new Set(to)];
  };
  const label = () => {
    const { part } = props;
    return phrases([
      part.title,
      part.folds > 0 ? counted(part.folds, "part") : part.scene,
      counted(part.beats, "line"),
      part.entry && t("The story starts here"),
      mark()?.words,
      next().length > 0 && t("leads to %{next}", { next: listed(next().map((part) => part.title)) }),
      part.said && t("begins: %{words}", { words: [part.said.name, part.said.words].filter(Boolean).join(": ") }),
    ]);
  };
  const commands = (): Commands => [
    { label: t("Open in the script"), icon: "speech", keys: "Enter", run: props.onOpen },
    { label: t("Play from here||the game"), icon: "play", disabled: props.part.beats === 0, run: props.onPlay },
    { label: props.part.folds > 0 ? t("Show the parts of this scene") : t("Show this scene as one card"), icon: "layers", run: props.onFold },
    ...(next().length > 0 ? [null] : []),
    ...next().map((part) => ({ label: t("Go on to %{title}", { title: part.title }), icon: "jump" as const, run: () => props.onGo(part.id) })),
  ];
  const faded = () => `transition-opacity duration-120 ${props.dim ? "opacity-30" : ""}`;
  const by = (shift: Shift | undefined, axis: "x" | "y"): AnimatedNode | number => shift?.[axis] ?? 0;
  return (
    <View
      class={`absolute ${props.held ? "z-10" : ""}`}
      style={{
        left: props.part.x - props.origin.x,
        top: props.part.y - props.origin.y,
        width: props.flow.card[0],
        height: props.flow.card[1],
        translate: [by(props.shift, "x"), by(props.shift, "y")],
      }}
    >
      {/* The ground does not show through one that fades. */}
      <View class="absolute inset-0 rounded-(--radius-card) bg-panel" />
      {/* A scene that is one card is a pile of them. */}
      <If when={props.part.folds > 0}>
        <View class={`absolute inset-x-4 -bottom-3 h-6 rounded-(--radius-card) border border-border bg-muted ${faded()}`} />
        <View class={`absolute inset-x-2 -bottom-1.5 h-6 rounded-(--radius-card) border border-border bg-card ${faded()}`} />
      </If>
      <ContextMenu commands={commands()} class="flex-1">
        <View
          focusable
          role="button"
          ref={props.ref}
          accessibilityLabel={label()}
          accessibilityState={{ selected: props.chosen }}
          accessibilityHint={t("Enter opens it in the script, the arrow keys go to its neighbours, with Alt they move it")}
          pan={props.drag}
          onPanStart={props.onHold}
          onPanEnd={({ value }) => props.onPut({ x: value?.x ?? 0, y: value?.y ?? 0 })}
          onFocus={props.onChoose}
          onPress={({ clickCount }) => (clickCount === 1 ? props.onPress() : props.onOpen())}
          onKeyDown={props.onKey}
          class={`flex-1 overflow-hidden rounded-(--radius-card) border bg-card transition-[background-color,border-color,box-shadow,opacity] duration-120 hover:bg-muted ${props.dim ? "opacity-30" : ""} ${
            !props.chosen ? TONES[mark()?.tone ?? "end"].border : props.far ? "border-accent outline-4 outline-accent" : "border-accent outline-1 outline-accent"
          } ${props.held ? "cursor-grabbing shadow-lg" : "cursor-pointer shadow-xs"} ${props.part.reachable ? "" : "border-dashed"} ${RING}`}
        >
          <View class="aspect-video w-full">
            <Seen studio={props.studio} picture={props.part.picture} far={props.far} marked={props.part.entry || mark() !== null} />
            <View class="absolute inset-x-2 bottom-2 flex-row gap-1">
              <If when={props.part.entry}>
                <Mark tone="start" words={t("Start")} far={props.far} />
              </If>
              <If when={mark()}>{(mark) => <Mark tone={mark().tone} words={mark().words} far={props.far} />}</If>
            </View>
          </View>
          <If when={props.far} else={<Told part={props.part} />}>
            <View class="flex-1 justify-center px-3">
              <Text class="line-clamp-2 text-title font-semibold text-foreground">{props.part.title}</Text>
            </View>
          </If>
        </View>
      </ContextMenu>
    </View>
  );
}

/** What is behind everyone; what is still to be made says what it will show. */
function Seen(props: { studio: Studio; picture: Picture | null; far: boolean; marked: boolean }): JSX.Element {
  return (
    <View class={`absolute inset-0 items-center justify-center bg-track px-4 ${props.marked && !props.far ? "pb-8" : ""}`}>
      <If when={props.picture} else={<Text class="text-note text-faint">{props.far ? "" : t("No background yet")}</Text>}>
        {(picture) => (
          <If
            when={picture().file}
            else={
              <If when={!props.far && picture().description} else={<Icon name="image" size={props.far ? "lg" : "md"} class="tint-faint" />}>
                {(words) => <Text class="line-clamp-4 text-center text-note text-muted-foreground">{words()}</Text>}
              </If>
            }
          >
            {(file) => <Image src={props.studio.url(file())} class="absolute inset-0 object-cover" />}
          </If>
        )}
      </If>
    </View>
  );
}

/** Its title, how it begins and where it is. */
function Told(props: { part: Part }): JSX.Element {
  return (
    <View class="flex-1 gap-0.5 px-3 pt-2 pb-2.5">
      <Text class="truncate text-body font-semibold text-foreground">{props.part.title}</Text>
      <If when={props.part.said} else={<Text class="flex-1 text-note text-faint">{t("Nothing is said yet")}</Text>}>
        {(said) => <First said={said()} />}
      </If>
      <View class="flex-row items-center gap-2">
        <Text class="flex-1 truncate text-note text-faint">{props.part.folds > 0 ? counted(props.part.folds, "part") : props.part.scene}</Text>
        <Text class="text-note text-faint tabular-nums">{counted(props.part.beats, "line")}</Text>
      </View>
    </View>
  );
}

function First(props: { said: Opening }): JSX.Element {
  return (
    <Text class="line-clamp-2 flex-1 text-note text-muted-foreground">
      <If when={props.said.name}>{(name) => <Text class="font-semibold text-foreground">{`${name()}  `}</Text>}</If>
      {props.said.words}
    </Text>
  );
}

/** Something to know about a part, on its picture. */
function Mark(props: { tone: keyof typeof TONES; words: string; far: boolean }): JSX.Element {
  const tone = () => TONES[props.tone];
  return (
    <View
      class={`shrink flex-row items-center gap-1 whitespace-nowrap rounded-(--radius-control) border border-border bg-card ${props.far ? "size-10 justify-center" : "h-6 px-1.5"}`}
    >
      <Icon name={tone().icon} size={props.far ? "lg" : "sm"} class={tone().tint} />
      <If when={!props.far}>
        <Text class={`truncate shrink text-note ${tone().text}`}>{props.words}</Text>
      </If>
      <Tooltip label={props.words} />
    </View>
  );
}
