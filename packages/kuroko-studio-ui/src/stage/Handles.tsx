import { computed, type GestureResponderEvent, Image, type JSX, type KeyEvent, resource, signal, untracked, View } from "nsh";
import { type CharacterSnapshot, spritesOf, type StageSnapshot } from "kuroko-player-ui";

import { spaced } from "../library/items";
import { Popover, RING } from "../ui";
import { t } from "../words";
import { Person } from "./Person";
import type { Rehearsal } from "./rehearsal";
import { HEIGHT, hold, round, seen, SLOTS, unitOf } from "./space";
import { edge, Tag } from "./Tag";
import { Thing } from "./Thing";

/** How wide somebody and a thing without a picture are for their height, as the player draws them. */
const FIGURE_ASPECT = 0.52;
const THING_ASPECT = 1;

/** The pointer has moved, and not only pressed. */
const SLACK = 3;
const NUDGE = 0.01;
/** How long the arrow keys rest before the place is written. */
const NUDGED_MS = 500;

export interface HandlesProps {
  rehearsal: Rehearsal;
  snapshot: StageSnapshot;
  url: (path: string) => string;
  width: number;
  height: number;
}

/** Everyone and everything on the stage, to change how they look and to take by the hand. */
export function Handles(props: HandlesProps): JSX.Element {
  const { held } = props.rehearsal;
  const at = (x: number, y: number) => seen(props.snapshot, props, { x, y });
  const carried = () => spritesOf(props.snapshot).find((character) => character.id === held());
  return (
    <View class="absolute inset-0 overflow-hidden" style={{ pointerEvents: "box-none" }}>
      <If when={carried()}>
        {(character) => (
          <Each of={SLOTS} key={(slot) => slot}>
            {(slot) => (
              <View
                class={`pointer-events-none absolute inset-y-0 w-px ${character().x === slot() ? "bg-accent" : "bg-white/25"}`}
                style={{ left: at(slot(), 0).x }}
              />
            )}
          </Each>
        )}
      </If>
      <Each of={spritesOf(props.snapshot) as CharacterSnapshot[]} key={(character) => character.id}>
        {(character) => (
          <Handle
            rehearsal={props.rehearsal}
            character={character()}
            url={props.url}
            unit={unitOf(props.snapshot, props)}
            foot={at(character().x, character().y)}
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
  const plain = untracked(() => props.character.prop) ? THING_ASPECT : FIGURE_ASPECT;
  const name = () => (props.character.prop ? spaced(props.character.name) : props.character.name);
  const aspect = resource(async () => {
    const path = picture();
    if (path === undefined) return plain;
    const { width, height } = await Image.getSize(props.url(path));
    return height > 0 ? width / height : plain;
  });
  const box = () => {
    const { anchor_x, anchor_y, scale } = props.character;
    const height = props.unit.height * HEIGHT * scale;
    const width = height * (aspect() ?? plain);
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
      label={name()}
      open={open()}
      placement="left"
      align="center"
      onOpenChange={open.set}
      trigger={
        <View
          role="button"
          accessibilityLabel={`${name()}, ${props.character.prop ? t("prop") : props.character.expression}`}
          accessibilityHint={props.character.prop
          ? t("Changes the size. Drag it, or press the arrow keys, to move it")
          : t("Changes the expression. Drag it, or press the arrow keys, to move it")}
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
          {/* A small prop has a name all the same. */}
          <View class="pointer-events-none absolute left-1 top-1 w-60 items-start">
            <Tag held={props.held || open()} label={props.held ? `${props.character.x}, ${props.character.y}` : name()} />
          </View>
        </View>
      }
    >
      <If when={props.character.prop} else={<Person rehearsal={rehearsal} character={props.character} />}>
        <Thing rehearsal={rehearsal} prop={props.character} />
      </If>
    </Popover>
  );
}
