import { computed, type GestureResponderEvent, Image, type JSX, type KeyEvent, resource, signal, Text, View } from "nsh";
import { type CharacterSnapshot, type StageSnapshot, stageRect } from "kuroko-player-ui";

import { RING } from "../ui";
import type { Rehearsal } from "./rehearsal";

/** How tall a sprite of scale 1 is against the stage, and how wide one without a picture: as the player draws them. */
const HEIGHT = 0.9;
const FIGURE_ASPECT = 0.52;

/** Where the script's named places are: `far_left` to `far_right`. */
const SLOTS = [0.15, 0.25, 0.35, 0.5, 0.65, 0.75, 0.85];
/** How near a place has to be to hold on to it. */
const REACH = 0.012;
/** The pointer has moved, and not only pressed. */
const SLACK = 3;
const NUDGE = 0.01;
/** How long the arrow keys rest before the place is written. */
const NUDGED_MS = 500;

const round = (value: number) => Math.round(value * 1000) / 1000;
const hold = (value: number, places: readonly number[]) =>
  places.find((place) => Math.abs(place - value) < REACH) ?? round(value);

export interface HandlesProps {
  rehearsal: Rehearsal;
  snapshot: StageSnapshot;
  url: (path: string) => string;
  width: number;
  height: number;
}

/** Everyone on the stage, to take by the hand. */
export function Handles(props: HandlesProps): JSX.Element {
  const held = signal<string | null>(null);
  const rect = () => stageRect(props.width, props.height, props.snapshot.width / props.snapshot.height);
  /** Stage coordinates as they are seen through the camera. */
  const seen = (x: number, y: number) => {
    const { zoom, x: panX, y: panY } = props.snapshot.camera;
    const { x: left, y: top, width, height } = rect();
    return {
      x: left + ((x - 0.5 - panX) * zoom + 0.5) * width,
      y: top + ((y - 0.5 - panY) * zoom + 0.5) * height,
    };
  };
  const carried = () => props.snapshot.characters.find((character) => character.id === held());
  return (
    <View class="absolute inset-0 overflow-hidden" style={{ pointerEvents: "box-none" }}>
      <If when={carried()}>
        {(character) => (
          <Each of={SLOTS} key={(slot) => slot}>
            {(slot) => (
              <View
                class={`pointer-events-none absolute inset-y-0 w-px ${character().x === slot() ? "bg-accent" : "bg-white/25"}`}
                style={{ left: seen(slot(), 0).x }}
              />
            )}
          </Each>
        )}
      </If>
      <Each of={props.snapshot.characters} key={(character) => character.id}>
        {(character) => (
          <Handle
            rehearsal={props.rehearsal}
            character={character()}
            url={props.url}
            unit={{ width: rect().width * props.snapshot.camera.zoom, height: rect().height * props.snapshot.camera.zoom }}
            foot={seen(character().x, character().y)}
            held={held() === character().id}
            onHold={(on) => held.set(on ? character().id : null)}
          />
        )}
      </Each>
    </View>
  );
}

interface HandleProps {
  rehearsal: Rehearsal;
  character: CharacterSnapshot;
  url: (path: string) => string;
  /** The stage's size through the camera. */
  unit: { width: number; height: number };
  foot: { x: number; y: number };
  held: boolean;
  onHold: (on: boolean) => void;
}

function Handle(props: HandleProps): JSX.Element {
  const { rehearsal } = props;
  const picture = computed(() => props.character.layers[0]);
  const aspect = resource(async () => {
    const path = picture();
    if (path === undefined) return FIGURE_ASPECT;
    const { width, height } = await Image.getSize(props.url(path));
    return height > 0 ? width / height : FIGURE_ASPECT;
  });
  const box = () => {
    const { anchor_x, anchor_y, scale } = props.character;
    const height = props.unit.height * HEIGHT * scale;
    const width = height * (aspect() ?? FIGURE_ASPECT);
    return { left: props.foot.x - anchor_x * width, top: props.foot.y - anchor_y * height, width, height };
  };

  let from = { pageX: 0, pageY: 0, x: 0, y: 0 };
  let moved = false;
  const grant = ({ pageX, pageY }: GestureResponderEvent) => {
    from = { pageX, pageY, x: props.character.x, y: props.character.y };
    moved = false;
    return true;
  };
  const drag = ({ pageX, pageY }: GestureResponderEvent) => {
    const [dx, dy] = [pageX - from.pageX, pageY - from.pageY];
    if (!moved && Math.hypot(dx, dy) < SLACK) return;
    if (!moved) props.onHold(true);
    moved = true;
    const { width, height } = props.unit;
    rehearsal.carry(props.character.id, hold(from.x + dx / width, SLOTS), hold(from.y + dy / height, [from.y, 1]));
  };
  const drop = () => {
    props.onHold(false);
    if (!moved) return rehearsal.step();
    if (props.character.x === from.x && props.character.y === from.y) rehearsal.letGo();
    else rehearsal.put(props.character.id, props.character.x, props.character.y);
  };

  let rest: number | undefined;
  const nudge = (event: KeyEvent) => {
    const by = event.modifiers.shift ? NUDGE * 5 : NUDGE;
    const steps: { [key: string]: [number, number] } = {
      ArrowLeft: [-by, 0],
      ArrowRight: [by, 0],
      ArrowUp: [0, -by],
      ArrowDown: [0, by],
    };
    const step = steps[event.key];
    if (step === undefined) return;
    const [x, y] = [round(props.character.x + step[0]), round(props.character.y + step[1])];
    props.onHold(true);
    rehearsal.carry(props.character.id, x, y);
    clearTimeout(rest);
    rest = setTimeout(() => {
      props.onHold(false);
      rehearsal.put(props.character.id, x, y);
    }, NUDGED_MS);
  };
  return (
    <View
      focusable
      role="button"
      accessibilityLabel={`${props.character.name}, ${props.character.expression}`}
      accessibilityHint="Drag it, or press the arrow keys, to place it on the stage"
      class={`group absolute cursor-grab rounded-sm border border-dashed ${props.held ? "cursor-grabbing border-accent" : "border-transparent hover:border-accent/70"} ${RING}`}
      style={{ ...box(), zIndex: props.character.z }}
      onStartShouldSetResponder={() => true}
      onResponderTerminationRequest={() => false}
      onResponderGrant={grant}
      onResponderMove={drag}
      onResponderRelease={drop}
      onResponderTerminate={() => {
        props.onHold(false);
        rehearsal.letGo();
      }}
      onKeyDown={nudge}
    >
      <View
        class={`pointer-events-none absolute top-1 left-1 rounded-(--radius-control) bg-tip px-1.5 py-0.5 ${props.held ? "" : "opacity-0 transition-opacity duration-120 group-hover:opacity-100 group-focus-visible:opacity-100"}`}
      >
        <Text class="text-note text-tip-foreground tabular-nums">
          {props.held ? `${props.character.x}, ${props.character.y}` : props.character.name}
        </Text>
      </View>
    </View>
  );
}
