// A copy of what is on the stage with something of the library in it. Nothing of it reaches the rehearsal or the script.

import { type CharacterSnapshot, type Keyframes, spritesOf, type StageCue, type StageSnapshot, type StageState } from "kuroko-player-ui";

import { layersOf, usualFace } from "../library/faces";
import type { Item } from "../library/items";
import { posed } from "../motion/motion";
import type { Studio } from "../studio";
import { HEIGHT } from "./space";

/** How high a prop is that nobody gave a size, against the stage. */
const SIZE = 0.3;
/** How long a change of the picture and the coming of an effect take in a demonstration, in milliseconds. */
const [CHANGE_MS, COMING_MS] = [1400, 400];

/** What a prop is called among those on the stage. */
export const propId = (key: string) => `prop:${key}`;

/** Somebody of the cast on the stage, as they would come in. */
export function personOn(studio: Studio, id: string, face: string | undefined, x: number, z: number): CharacterSnapshot | null {
  const card = studio.character(id);
  if (card === undefined) return null;
  const expression = face ?? usualFace(card);
  const drawn = layersOf(studio, card, expression).length > 0 ? card.sprites[expression] : undefined;
  return {
    id,
    name: card.name,
    color: card.theme_color,
    expression,
    layers: drawn?.layers ?? [],
    offsets: drawn?.offsets,
    placeholder: card.sprites[expression]?.description ?? null,
    facing: card.facing,
    x,
    y: 1,
    anchor_x: card.anchor[0],
    anchor_y: card.anchor[1],
    scale: card.default_scale,
    flip: false,
    z,
    brightness: 1,
    speaking: false,
  };
}

/** A prop on the stage, as it would come in. */
export function propOn(studio: Studio, key: string, place: { x: number; y: number }, z: number): CharacterSnapshot {
  const { assets, unresolved } = studio.snapshot();
  const file = assets.find((asset) => asset.kind === "prop" && asset.key === key)?.file;
  return {
    id: propId(key),
    prop: true,
    name: key,
    color: "#94a3b8",
    expression: "",
    layers: file === undefined ? [] : [file],
    placeholder: unresolved.find((asset) => asset.kind === "prop" && asset.key === key)?.description ?? null,
    facing: "right",
    ...place,
    anchor_x: 0.5,
    anchor_y: 0.5,
    scale: SIZE / HEIGHT,
    flip: false,
    z,
    brightness: 1,
    speaking: false,
  };
}

/** The stage with another picture behind everything. An event picture has everyone in it. */
export function backdropOn(studio: Studio, kind: "bg" | "cg", key: string, { characters, props }: StageSnapshot): Partial<StageSnapshot> {
  const { assets, unresolved } = studio.snapshot();
  const path = assets.find((asset) => asset.kind === kind && asset.key === key)?.file ?? null;
  const description = unresolved.find((asset) => asset.kind === kind && asset.key === key)?.description ?? null;
  return { backdrop: { kind, key, path, description }, characters: kind === "cg" ? [] : characters, props: kind === "cg" ? [] : props };
}

/** A stage with nobody on it. */
function empty(studio: Studio): StageSnapshot {
  const { width, height, fit_mode } = studio.snapshot().manifest.stage;
  return { width, height, fit_mode, backdrop: null, video: null, characters: [], camera: { zoom: 1, x: 0, y: 0 }, effects: [] };
}

/** What a movement can be shown on: who is on the stage, the props, and the camera. */
export function movable(scene: StageSnapshot | null): { id: string; name: string | null }[] {
  return [...(scene === null ? [] : spritesOf(scene).map(({ id, name }) => ({ id, name }))), { id: "camera", name: null }];
}

/** The two pictures a transition is shown between: the one on the stage, and another one of the game. */
export function between(studio: Studio, scene: StageSnapshot | null): [string | null, string | null] {
  const drawn = studio.snapshot().assets.filter(({ kind }) => kind === "bg").map(({ key }) => key);
  const now = scene?.backdrop?.kind === "bg" && drawn.includes(scene.backdrop.key) ? scene.backdrop.key : (drawn[0] ?? null);
  return [now, drawn.find((key) => key !== now) ?? null];
}

export interface Demonstration {
  /** The stage before it. A change needs one to come from. */
  first: StageState;
  /** The stage with it; what comes to it by a cue takes `lasts` milliseconds. */
  then: StageState;
  lasts: number;
}

/** What is shown of `item` on a copy of `scene`; the `turn`th time a change goes the other way. */
export function demonstration(studio: Studio, item: Item, scene: StageSnapshot | null, turn: number): Demonstration {
  const base = scene ?? empty(studio);
  const still = (changes: Partial<StageSnapshot>): StageState => ({ snapshot: { ...base, ...changes }, cues: [], instant: true });
  const only = (changes: Partial<StageSnapshot>): Demonstration => ({ first: still(changes), then: still(changes), lasts: 0 });
  const led = (from: Partial<StageSnapshot>, to: Partial<StageSnapshot>, cues: StageCue[], lasts: number): Demonstration => ({
    first: still(from),
    then: { snapshot: { ...base, ...to }, cues, instant: false },
    lasts,
  });
  const { kind, key } = item;
  switch (kind) {
    case "bg":
    case "cg":
      return only(backdropOn(studio, kind, key, base));
    case "prop": {
      const props = base.props ?? [];
      if (props.some(({ id }) => id === propId(key))) return only({});
      return only({ props: [...props, propOn(studio, key, { x: 0.5, y: 0.45 }, spritesOf(base).length)] });
    }
    case "character": {
      const there = base.characters.find(({ id }) => id === key);
      const coming = personOn(studio, key, item.expression, there?.x ?? 0.5, there?.z ?? base.characters.length);
      if (coming === null) return only({});
      const { expression, layers, offsets, placeholder } = coming;
      return only({
        characters: there
          ? base.characters.map((other) => (other.id === key ? { ...other, expression, layers, offsets, placeholder } : other))
          : [...base.characters, coming],
      });
    }
    case "mask":
    case "transition": {
      const pictures = between(studio, scene);
      if (turn % 2 === 1) pictures.reverse();
      const [from, to] = pictures.map((name) => (name === null ? { backdrop: null } : { backdrop: backdropOn(studio, "bg", name, base).backdrop }));
      const mask = kind === "mask" ? studio.snapshot().assets.find((asset) => asset.kind === "mask" && asset.key === key)?.file : undefined;
      return led(from!, to!, [{ cue: "backdrop", transition: kind === "mask" ? "rule" : key, mask, duration_ms: CHANGE_MS }], CHANGE_MS);
    }
    case "effect":
    case "particle": {
      const others = base.effects.filter(({ name }) => name !== key);
      return led({ effects: others }, { effects: [...others, { name: key, intensity: 1 }] }, [{ cue: "effect", name: key, duration_ms: COMING_MS }], COMING_MS);
    }
    default:
      return only({});
  }
}

/** The stage at the moment `ms` of a movement of `who`. */
export function moment(studio: Studio, keyframes: Keyframes, scene: StageSnapshot | null, who: string, ms: number): StageState {
  const base = scene ?? empty(studio);
  return { snapshot: { ...base, ...posed(base, who, ms, keyframes) }, cues: [], instant: true };
}
