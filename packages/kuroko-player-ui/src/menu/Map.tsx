import { Canvas, type CanvasRenderingContext2D, computed, keymap, List, Path2D, signal, Text, token, View, type ViewRef } from "nsh";
import { Button } from "nsh/base";
import { t } from "nsh/i18n";

import { Camera } from "../board/camera";
import { ARROWS, type Box, head, type Link, lineOf, linksOf, nearest, trace } from "../board/links";
import type { Player } from "../player";
import type { MapPart, MapWay, StoryMap } from "../runtime/protocol";
import { FrameContext, Icon, IconButton, type IconName, PRESSABLE, Tabs, useControl } from "../ui";
import { Scenery } from "./Scenery";

/** The zoom below which the words of a card are too small to read. */
const READABLE = 0.6;
const NEARER = 1.25;
/** How wide the picture of a card is to its height. */
const PICTURE = 16 / 9;

/** What there is to know of a part beside its title: the more important first. */
function notes(part: MapPart): { icon: IconName; words: string }[] {
  return [
    ...part.endings.map(({ title, reached }) => ({
      icon: reached ? ("ending" as const) : ("lock" as const),
      words: reached ? (title ?? t("gallery.unnamed")) : t("gallery.unreached"),
    })),
    ...(part.open > 0 ? [{ icon: "ways" as const, words: t("map.open", { count: part.open }) }] : []),
  ];
}

/** All of that in words, for who does not see the card. */
const told = (part: MapPart) =>
  [part.here ? t("map.here") : null, part.scene, part.said, ...notes(part).map(({ words }) => words)].filter((words) => words !== null && words !== "").join(". ");

function Here() {
  return (
    <View class="h-6 flex-row items-center self-start rounded-(--radius) bg-primary px-2">
      <Text class="text-xs font-medium text-primary-foreground">{t("map.here")}</Text>
    </View>
  );
}

interface CardProps {
  player: Player;
  part: MapPart;
  /** How large it is. */
  width: number;
  height: number;
  /** The one that Tab stops at. */
  current: boolean;
  ref: (card: ViewRef) => void;
  onFocus: () => void;
  onHover: (over: boolean) => void;
}

/** A part of the story the player has read. */
function Card(props: CardProps) {
  const { player } = props;
  const part = () => props.part;
  const { moved, press, ring } = useControl(() => player.askRevisit(part()), { ref: props.ref, label: () => part().title ?? "", hint: () => told(part()) });
  const note = () => notes(part())[0] ?? null;
  return (
    <Button
      ref={moved.ref}
      focusable={props.current}
      accessibilityLabel={part().title}
      accessibilityDescription={told(part())}
      onFocusIn={() => {
        moved.onFocusIn?.();
        props.onFocus();
      }}
      onFocusOut={() => moved.onFocusOut?.()}
      onMouseEnter={() => {
        moved.onMouseEnter?.();
        props.onHover(true);
      }}
      onMouseLeave={() => {
        moved.onMouseLeave?.();
        props.onHover(false);
      }}
      onPress={press}
      class={`absolute overflow-hidden rounded-(--radius) border bg-card hover:border-primary focus-visible:border-primary ${part().here ? "border-primary" : "border-border"} ${PRESSABLE} ${ring()}`}
      style={{ left: part().x, top: part().y, width: props.width, height: props.height }}
    >
      <View style={{ height: props.width / PICTURE }}>
        <Scenery player={player} picture={part().picture} />
        <If when={part().here}>
          <View class="absolute bottom-2 start-2">
            <Here />
          </View>
        </If>
      </View>
      <View class="flex-1 justify-center gap-0.5 px-3">
        <Text class="text-base leading-5 font-semibold text-card-foreground" style={{ numberOfLines: 1 }}>
          {part().title}
        </Text>
        <If when={note()} else={<Quiet words={part().scene ?? part().said} />}>
          {(note) => (
            <View class="flex-row items-center gap-1.5">
              <Icon name={note().icon} size="sm" class="tint-muted-foreground" />
              <Text class="flex-1 text-xs text-muted-foreground" style={{ numberOfLines: 1 }}>
                {note().words}
              </Text>
            </View>
          )}
        </If>
      </View>
    </Button>
  );
}

function Quiet(props: { words: string | null }) {
  return (
    <If when={props.words}>
      {(words) => (
        <Text class="text-xs text-muted-foreground" style={{ numberOfLines: 1 }}>
          {words()}
        </Text>
      )}
    </If>
  );
}

/** The parts as cards on a board that can be moved and zoomed, with the ways between them. */
function Board(props: { player: Player; map: StoryMap; camera: Camera }) {
  const { player, camera } = props;
  const [width, height] = props.map.card;
  const links = computed(() => linksOf<MapPart, MapWay>(props.map));
  const lines = computed(() =>
    links().map((link) => {
      const line = lineOf(link, props.map.card);
      const path = new Path2D();
      trace(path, line);
      return { link, line, path };
    }),
  );
  const known = () => props.map.parts.filter((part) => part.id !== null);
  const start = () => known().find((part) => part.here) ?? known()[0];
  const current = signal(start()?.id ?? null);
  const hovered = signal<string | null>(null);
  const cards = new Map<string, ViewRef>();
  const boxOf = ({ x, y }: MapPart): Box => ({ x, y, width, height });
  const whole = (): Box => ({ x: 0, y: 0, width: props.map.size[0], height: props.map.size[1] });

  const go = (part: MapPart | undefined) => {
    if (part?.id == null) return;
    current.set(part.id);
    cards.get(part.id)?.focus();
    camera.reveal(boxOf(part));
  };
  const near = ({ from, to }: Link<MapPart, MapWay>) => {
    const at = hovered() ?? current();
    return at !== null && (from.id === at || to.id === at);
  };
  const draw = (cx: CanvasRenderingContext2D) => {
    cx.translate(camera.x, camera.y);
    cx.scale(camera.zoom, camera.zoom);
    // Those of the card that is looked at lie above the rest.
    for (const { link, line, path } of [...lines()].sort((a, b) => Number(near(a.link)) - Number(near(b.link)))) {
      const color = token(near(link) ? "primary" : "muted-foreground");
      cx.globalAlpha = near(link) ? 1 : 0.5;
      cx.strokeStyle = color;
      cx.fillStyle = color;
      cx.lineWidth = near(link) ? 2 : 1.5;
      // The story comes back from there.
      cx.setLineDash(link.ways.every((way) => way.call) ? [6, 5] : []);
      cx.stroke(path);
      cx.setLineDash([]);
      cx.beginPath();
      head(cx, line);
      cx.fill();
    }
  };
  let looked = false;
  return (
    <View
      role="group"
      accessibilityLabel={t("map.board")}
      class="flex-1 overflow-hidden rounded-(--radius) border border-border bg-muted/40"
      onLayout={({ bounds: { size } }) => {
        camera.view = size;
        if (looked || size.width === 0) return;
        looked = true;
        camera.show(whole(), READABLE, false);
        const part = start();
        if (part) camera.reveal(boxOf(part), false);
      }}
      onWheel={(event) => camera.wheel(event)}
      onPinch={({ delta, position }) => camera.zoomBy(1 + delta, position, false)}
      onKeyDown={({ key }) => {
        const way = ARROWS[key];
        const from = known().find((part) => part.id === current());
        if (way !== undefined && from !== undefined) go(nearest(known(), from, ...way));
      }}
    >
      <Canvas
        testID="map"
        accessibilityElementsHidden
        class="absolute inset-0 cursor-grab active:cursor-grabbing"
        pan={{ x: camera.x, y: camera.y }}
        onPanEnd={({ value }) => camera.dropped(value ?? {})}
        draw={draw}
      />
      <View
        class="absolute top-0 left-0"
        style={{
          // The board is drawn from its left; what the cards say follows the language by itself.
          direction: "ltr",
          pointerEvents: "box-none",
          width: whole().width,
          height: whole().height,
          transformOrigin: "top left",
          transform: [{ translateX: camera.x }, { translateY: camera.y }, { scale: camera.zoom }],
        }}
      >
        <Each of={props.map.parts} key={(part, at) => part.id ?? at}>
          {(part) => (
            <If when={part().id !== null} else={<Unread part={part()} width={width} height={height} />}>
              <Card
                player={player}
                part={part()}
                width={width}
                height={height}
                current={current() === part().id}
                ref={(card) => cards.set(part().id!, card)}
                onFocus={() => {
                  current.set(part().id);
                  camera.reveal(boxOf(part()));
                }}
                onHover={(over) => hovered.set(over ? part().id : null)}
              />
            </If>
          )}
        </Each>
      </View>
    </View>
  );
}

/** A part the player has yet to find. The counts above speak of it. */
function Unread(props: { part: MapPart; width: number; height: number }) {
  return (
    <View
      accessibilityElementsHidden
      class="pointer-events-none absolute items-center justify-center rounded-(--radius) border border-dashed border-border bg-background"
      style={{ left: props.part.x, top: props.part.y, width: props.width, height: props.height }}
    >
      <Icon name="lock" class="tint-muted-foreground" />
    </View>
  );
}

function Row(props: { player: Player; part: MapPart }) {
  const { player } = props;
  const frame = FrameContext();
  const part = () => props.part;
  const { moved, press, ring } = useControl(() => player.askRevisit(part()), { label: () => part().title ?? "", hint: () => told(part()) });
  return (
    <Button
      {...moved}
      accessibilityLabel={part().title}
      accessibilityDescription={told(part())}
      onPress={press}
      class={`flex-row items-center gap-4 overflow-hidden rounded-(--radius) border bg-card pe-5 hover:border-primary ${part().here ? "border-primary" : "border-border"} ${PRESSABLE} ${ring()}`}
    >
      <View class={frame().compact ? "h-20 w-28" : "h-20 w-36"}>
        <Scenery player={player} picture={part().picture} small />
      </View>
      <View class="flex-1 gap-1 py-2">
        <View class="flex-row items-center gap-2">
          <Text class="shrink text-base font-semibold text-card-foreground" style={{ numberOfLines: 1 }}>
            {part().title}
          </Text>
          <Quiet words={part().scene} />
        </View>
        <Text class="text-sm text-muted-foreground" style={{ numberOfLines: 1 }}>
          {part().said ?? ""}
        </Text>
      </View>
      <View class="items-end gap-1">
        <If when={part().here}>
          <Here />
        </If>
        <If when={!frame().compact}>
          <Each of={notes(part()).slice(0, 2)} key="index">
            {(note) => (
              <View class="flex-row items-center gap-1.5">
                <Icon name={note().icon} size="sm" class="tint-muted-foreground" />
                <Text class="text-sm text-muted-foreground">{note().words}</Text>
              </View>
            )}
          </Each>
        </If>
      </View>
    </Button>
  );
}

/** The parts in the order of the story: the same as the map, for a small screen and for who does not see it. */
function Parts(props: { player: Player; map: StoryMap }) {
  const known = () => props.map.parts.filter((part) => part.id !== null);
  const here = known().findIndex((part) => part.here);
  return (
    <List
      each={known()}
      keyExtractor={(part) => part.id!}
      estimatedItemSize={82}
      initialScrollIndex={Math.max(0, here)}
      class="flex-1"
      contentStyle={{ gap: 8, paddingBottom: 24 }}
    >
      {(part) => <Row player={props.player} part={part()} />}
    </List>
  );
}

type Look = "map" | "list";

/** The map of the story: what was read, how it hangs together, and the way back to every part. */
export function StoryMapPage(props: { player: Player }) {
  const { player } = props;
  const frame = FrameContext();
  const map = computed(() => player.storyMap());
  const camera = new Camera();
  // On a small screen there is more to read in a list.
  const look = signal((player.tabs.get("map") as Look | undefined) ?? (frame().compact ? "list" : "map"));
  const show = (value: Look) => {
    player.tabs.set("map", value);
    look.set(value);
  };
  const nearer = () => camera.zoomBy(NEARER);
  const farther = () => camera.zoomBy(1 / NEARER);
  const whole = () => camera.show({ x: 0, y: 0, width: map()!.size[0], height: map()!.size[1] });
  const zooms = (does: () => void) => () => look() === "map" && does();
  keymap.bind({ plus: zooms(nearer), "=": zooms(nearer), "-": zooms(farther), "0": zooms(whole) }, { when: "notEditing" });
  return (
    <If
      when={map() !== null && map()!.seen > 0}
      else={
        <View class="flex-1 items-center gap-3 py-24">
          <Icon name="map" size="lg" class="tint-muted-foreground" />
          <Text class="text-base text-muted-foreground">{t("map.empty")}</Text>
        </View>
      }
    >
      <View class="flex-1 gap-4 pb-6">
        <View class="flex-row flex-wrap items-center gap-x-4 gap-y-2">
          <Tabs
            label={t("map.views")}
            variant="row"
            items={[
              { value: "map" as const, label: t("map.map") },
              { value: "list" as const, label: t("map.list") },
            ]}
            value={look()}
            onChange={show}
          />
          <Text class="text-sm text-muted-foreground tabular-nums">{t("map.parts", { seen: map()!.seen, all: map()!.count })}</Text>
          <If when={map()!.endings > 0}>
            <Text class="text-sm text-muted-foreground tabular-nums">{t("map.endings", { seen: map()!.endings_seen, all: map()!.endings })}</Text>
          </If>
          <View class="flex-1" />
          <If when={look() === "map"}>
            <View class="-my-1 flex-row">
              <IconButton icon="farther" label={t("map.farther")} onPress={farther} />
              <IconButton icon="nearer" label={t("map.nearer")} onPress={nearer} />
              <IconButton icon="whole" label={t("map.whole")} onPress={whole} />
            </View>
          </If>
        </View>
        <Each of={[look()]} key={(name) => name}>
          {(name) => (name() === "map" ? <Board player={player} map={map()!} camera={camera} /> : <Parts player={player} map={map()!} />)}
        </Each>
      </View>
    </If>
  );
}
