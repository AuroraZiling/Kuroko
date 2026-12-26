// The stage, for what is dragged onto it out of the lists.

import { spritesOf } from "kuroko-player-ui";

import { type Landing, type Place, type Point, Spot } from "../library/hand";
import { type Item, spaced } from "../library/items";
import { t } from "../words";
import type { Rehearsal } from "./rehearsal";
import { backdropOn, personOn, propId, propOn } from "./demo";
import { hold, placeAt, round, SLOTS } from "./space";


/** Shows on the stage what letting go would do there, and does it. */
export function stagePlace(rehearsal: Rehearsal): Place {
  const { studio } = rehearsal;
  const spot = new Spot(() => rehearsal.view);
  /** Where on the stage somebody would stand. */
  let at: Point | undefined;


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
    const coming = personOn(studio, id, face, at.x, scene.characters.length);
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
    const id = propId(key);
    rehearsal.held.set(id);
    if (scene.props?.some((other) => other.id === id)) {
      rehearsal.carry(id, place.x, place.y);
      return { lands: true, says: t("Stands here"), drawn: true };
    }
    const coming = propOn(studio, key, place, spritesOf(scene).length);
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
        rehearsal.preview((now) => backdropOn(studio, kind, key, now));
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
