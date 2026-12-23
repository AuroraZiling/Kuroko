import { computed, type GestureResponderEvent, Image, type JSX, type KeyEvent, resource, signal, View } from "nsh";
import { type CharacterSnapshot, type StageSnapshot, stageRect } from "kuroko-player-ui";

import { Popover, RING } from "../ui";
import { Person, PLACES } from "./Person";
import type { Rehearsal } from "./rehearsal";
import { edge, Tag } from "./Tag";

/** How tall a sprite of scale 1 is against the stage, and how wide one without a picture: as the player draws them. */
const HEIGHT = 0.9;
const FIGURE_ASPECT = 0.52;

const SLOTS = PLACES.map(({ x }) => x);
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

/** Everyone on the stage, to change how they look and to take by the hand. */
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
  const open = signal(false);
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

  // A press opens what there is to change; one that moves takes them along.
  let from = { pageX: 0, pageY: 0, x: 0, y: 0 };
  let way = { dx: 0, dy: 0 };
  const moves = (_: unknown, { dx, dy }: { dx: number; dy: number }) => {
    way = { dx, dy };
    return Math.hypot(dx, dy) > SLACK;
  };
  const lift = ({ pageX, pageY }: GestureResponderEvent) => {
    from = { pageX: pageX - way.dx, pageY: pageY - way.dy, x: props.character.x, y: props.character.y };
    open.set(false);
    props.onHold(true);
    return true;
  };
  const drag = ({ pageX, pageY }: GestureResponderEvent) => {
    const { width, height } = props.unit;
    const [x, y] = [from.x + (pageX - from.pageX) / width, from.y + (pageY - from.pageY) / height];
    rehearsal.carry(props.character.id, hold(x, SLOTS), hold(y, [from.y, 1]));
  };
  const drop = () => {
    props.onHold(false);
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
    <Popover
      label={props.character.name}
      open={open()}
      placement="left"
      align="center"
      onOpenChange={open.set}
      trigger={
        <View
          role="button"
          accessibilityLabel={`${props.character.name}, ${props.character.expression}`}
          accessibilityHint="Changes the expression. Drag it, or press the arrow keys, to move it"
          class={`group absolute items-start rounded-sm p-1 ${props.held ? "cursor-grabbing" : "cursor-grab"} ${edge(props.held || open())} ${RING}`}
          style={{ ...box(), zIndex: props.character.z }}
          onMoveShouldSetResponder={moves}
          onResponderTerminationRequest={() => false}
          onResponderGrant={lift}
          onResponderMove={drag}
          onResponderRelease={drop}
          onResponderTerminate={() => {
            props.onHold(false);
            rehearsal.letGo();
          }}
          onKeyDown={nudge}
        >
          <Tag held={props.held || open()} label={props.held ? `${props.character.x}, ${props.character.y}` : props.character.name} />
        </View>
      }
    >
      <Person rehearsal={rehearsal} character={props.character} />
    </Popover>
  );
}
