// The stage, for what is dragged onto it out of the lists.

import type { CharacterSnapshot } from "kuroko-player-ui";

import { layersOf, usualFace } from "../library/faces";
import { type Landing, type Place, type Point, Spot } from "../library/hand";
import { type Item, spaced } from "../library/items";
import type { Rehearsal } from "./rehearsal";
import { hold, placeAt, SLOTS } from "./space";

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
    const layers = layersOf(studio, card, expression).length > 0 ? card.sprites[expression]!.layers : [];
    return {
      id,
      name: card.name,
      color: card.theme_color,
      expression,
      layers,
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
      const layers = studio.character(id)?.sprites[face]?.layers ?? [];
      const changed = { ...there, expression: face, layers };
      rehearsal.held.set(null);
      rehearsal.preview(({ characters }) => ({ characters: characters.map((other) => (other.id === id ? changed : other)) }));
      return { lands: true, says: `From “${spaced(there.expression)}”`, drawn: true };
    }
    const x = hold(placeAt(scene, rect, { x: page.x - rect.x, y: page.y - rect.y }).x, SLOTS);
    at = { x: Math.min(1, Math.max(0, x)), y: 1 };
    rehearsal.held.set(id);
    if (there) {
      rehearsal.carry(id, at.x, at.y);
      return { lands: true, says: "Stands here", drawn: true };
    }
    const coming = entering(id, face, at.x);
    if (coming === null) return { lands: false };
    rehearsal.preview(({ characters }) => ({ characters: [...characters, coming] }));
    return { lands: true, says: "Comes in here", drawn: true };
  };

  const landing = (item: Item, page: Point): Landing => {
    if (item.kind === "variable") return { lands: false, says: "Variables go into the script" };
    if (rehearsal.place() === null) return { lands: false, says: "No line is on the stage" };
    switch (item.kind) {
      case "character":
        return person(item.key, item.expression, page);
      case "bg":
      case "cg": {
        const { kind, key } = item;
        const path = studio.snapshot().assets.find((asset) => asset.kind === kind && asset.key === key)?.file ?? null;
        const description = studio.snapshot().unresolved.find((asset) => asset.kind === kind && asset.key === key)?.description;
        rehearsal.preview(({ characters }) => ({
          backdrop: { kind, key, path, description: description ?? null },
          // An event picture has everyone in it.
          characters: kind === "cg" ? [] : characters,
        }));
        return { lands: true, says: "From this line on", drawn: true };
      }
      case "mask": {
        const shown = rehearsal.scene()?.backdrop;
        return shown
          ? { lands: true, says: `“${spaced(shown.key)}” comes with it` }
          : { lands: false, says: "No picture is there to come with it" };
      }
      case "voice":
        return { lands: true, says: "The voice of this line" };
      default:
        return { lands: true, says: "At this line" };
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
      rehearsal.take(item, place);
    },
  };
}
