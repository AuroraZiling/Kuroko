// The stage, for what is dragged onto it out of the lists.

import { type CharacterSnapshot, spritesOf } from "kuroko-player-ui";

import { layersOf, usualFace } from "../library/faces";
import { type Landing, type Place, type Point, Spot } from "../library/hand";
import { type Item, spaced } from "../library/items";
import { t } from "../words";
import type { Rehearsal } from "./rehearsal";
import { HEIGHT, hold, placeAt, round, SLOTS } from "./space";

/** What a prop is called among those on the stage. */
const idOf = (key: string) => `prop:${key}`;
/** How high a prop is that nobody gave a size, against the stage. */
const SIZE = 0.3;

/** Shows on the stage what letting go would do there, and does it. */
export function stagePlace(rehearsal: Rehearsal): Place {
  const { studio } = rehearsal;
  const spot = new Spot(() => rehearsal.view);
  /** Where on the stage somebody would stand. */
  let at: Point | undefined;

  /** Somebody of the cast on the stage, as they would come in. */
  const entering = (id: string, face: string | undefined, x: number): CharacterSnapshot | null => {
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
      z: rehearsal.scene()?.characters.length ?? 0,
      brightness: 1,
      speaking: false,
    };
  };

  const person = (id: string, face: string | undefined, page: Point): Landing => {
    const rect = spot.rect()!;
    const scene = rehearsal.scene()!;
    const there = scene.characters.find((other) => other.id === id);
    if (there && face !== undefined) {
      const { layers = [], offsets } = studio.character(id)?.sprites[face] ?? {};
      const changed = { ...there, expression: face, layers, offsets };
      rehearsal.held.set(null);
      rehearsal.preview(({ characters }) => ({ characters: characters.map((other) => (other.id === id ? changed : other)) }));
      return { lands: true, says: t("From “%{expression}”", { expression: spaced(there.expression) }), drawn: true };
    }
    const x = hold(placeAt(scene, rect, { x: page.x - rect.x, y: page.y - rect.y }).x, SLOTS);
    at = { x: Math.min(1, Math.max(0, x)), y: 1 };
    rehearsal.held.set(id);
    if (there) {
      rehearsal.carry(id, at.x, at.y);
      return { lands: true, says: t("Stands here"), drawn: true };
    }
    const coming = entering(id, face, at.x);
    if (coming === null) return { lands: false };
    rehearsal.preview(({ characters }) => ({ characters: [...characters, coming] }));
    return { lands: true, says: t("Comes in here"), drawn: true };
  };

  const thing = (key: string, page: Point): Landing => {
    const rect = spot.rect()!;
    const scene = rehearsal.scene()!;
    const { x, y } = placeAt(scene, rect, { x: page.x - rect.x, y: page.y - rect.y });
    const inside = (value: number) => Math.min(1, Math.max(0, value));
    const place = { x: inside(hold(x, SLOTS)), y: inside(round(y)) };
    at = place;
    const id = idOf(key);
    rehearsal.held.set(id);
    if (scene.props?.some((other) => other.id === id)) {
      rehearsal.carry(id, place.x, place.y);
      return { lands: true, says: t("Stands here"), drawn: true };
    }
    const { assets, unresolved } = studio.snapshot();
    const file = assets.find((asset) => asset.kind === "prop" && asset.key === key)?.file;
    const coming: CharacterSnapshot = {
      id,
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
      z: spritesOf(scene).length,
      brightness: 1,
      speaking: false,
    };
    rehearsal.preview(({ props = [] }) => ({ props: [...props, coming] }));
    return { lands: true, says: t("Comes in here"), drawn: true };
  };

  const landing = (item: Item, page: Point): Landing => {
    if (item.kind === "variable") return { lands: false, says: t("Variables go into the script") };
    if (rehearsal.place() === null) return { lands: false, says: t("No line is on the stage") };
    switch (item.kind) {
      case "character":
        return person(item.key, item.expression, page);
      case "prop":
        return thing(item.key, page);
      case "bg":
      case "cg": {
        const { kind, key } = item;
        const path = studio.snapshot().assets.find((asset) => asset.kind === kind && asset.key === key)?.file ?? null;
        const description = studio.snapshot().unresolved.find((asset) => asset.kind === kind && asset.key === key)?.description;
        rehearsal.preview(({ characters, props }) => ({
          backdrop: { kind, key, path, description: description ?? null },
          // An event picture has everyone in it.
          characters: kind === "cg" ? [] : characters,
          props: kind === "cg" ? [] : props,
        }));
        return { lands: true, says: t("From this line on"), drawn: true };
      }
      case "mask": {
        const shown = rehearsal.scene()?.backdrop;
        return shown
          ? { lands: true, says: t("“%{key}” comes with it", { key: spaced(shown.key) }) }
          : { lands: false, says: t("No picture is there to come with it") };
      }
      case "voice":
        return { lands: true, says: t("The voice of this line") };
      default:
        return { lands: true, says: t("At this line") };
    }
  };

  const leave = () => {
    at = undefined;
    rehearsal.held.set(null);
    rehearsal.targeted.set(false);
    rehearsal.letGo();
  };
  return {
    over: (item, page) => {
      if (!rehearsal.inView() || !spot.has(page)) return null;
      const now = landing(item, page);
      rehearsal.targeted.set(now.lands && now.drawn !== true);
      return now;
    },
    leave,
    drop: (item) => {
      const place = at;
      at = undefined;
      rehearsal.held.set(null);
      rehearsal.targeted.set(false);
      if (place === undefined) return studio.hand.put(item);
      rehearsal.take(item, place);
      // Out of the Bible, to where it was put.
      studio.toScript();
    },
  };
}
