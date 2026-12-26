// What the lists hold, and what the script says to have it.

import { type Layer, spritesOf } from "kuroko-player-ui";

import { setField } from "../native/script";
import type { AssetKind, Json, Snapshot, VariableDecl } from "../native/types";
import { directiveName, readCard } from "../script/directives";
import type { Studio } from "../studio";
import type { IconName } from "../ui";
import { w } from "../words";
import { layersOf, usualFace } from "./faces";

/** What a file is to the script. */
export type FileKind = Exclude<AssetKind, "sprite" | "face" | "model">;
export type PictureKind = "bg" | "cg" | "prop" | "mask" | "video";
export type SoundKind = "bgm" | "bgs" | "se" | "voice";
/** What a game brings itself to be seen on its stage, written and not drawn. */
export type ProgramKind = "effect" | "particle" | "transition";

export const PICTURES: readonly PictureKind[] = ["bg", "cg", "prop", "mask", "video"];
export const PROGRAMS: readonly ProgramKind[] = ["particle", "effect", "transition"];
export const SOUNDS: readonly SoundKind[] = ["bgm", "bgs", "se", "voice"];

/** Something of the game that can be put into the script. */
export type Item =
  | { kind: FileKind; key: string }
  /** Somebody, by id: with one of their faces, or as they usually look. */
  | { kind: "character"; key: string; expression?: string }
  /** A variable, as scripts write it. */
  | { kind: "variable"; key: string }
  /** A movement, by name. */
  | { kind: "animation"; key: string };

export const FILES: { readonly [kind in FileKind]: { title: string; one: string; icon: IconName } } = {
  bg: { title: w("Backgrounds"), one: w("background"), icon: "image" },
  cg: { title: w("Event pictures"), one: w("event picture"), icon: "image" },
  prop: { title: w("Props"), one: w("prop"), icon: "flag" },
  mask: { title: w("Transition masks"), one: w("transition mask"), icon: "layers" },
  video: { title: w("Videos"), one: w("video"), icon: "film" },
  bgm: { title: w("Music"), one: w("music"), icon: "music" },
  bgs: { title: w("Ambience"), one: w("ambience"), icon: "music" },
  se: { title: w("Sounds"), one: w("sound"), icon: "sound" },
  voice: { title: w("Voices"), one: w("voice"), icon: "speech" },
  font: { title: w("Fonts"), one: w("font"), icon: "paragraph" },
  ui: { title: w("Pictures of the interface"), one: w("picture of the interface"), icon: "palette" },
  effect: { title: w("Effects"), one: w("effect"), icon: "effect" },
  particle: { title: w("Weather"), one: w("kind of weather"), icon: "effect" },
  transition: { title: w("Transitions"), one: w("transition"), icon: "layers" },
};

/** How a picture follows a mask: `rule("wipe", 1s)`. */
const following = (mask: string) => `rule(${JSON.stringify(mask)}, 1s)`;

/** How a picture comes with a transition of the game's own. */
const through = (transition: string) => `${transition}(1s)`;

/** What declares a variable; nothing for one that is not there. */
export function declared(snapshot: Snapshot, path: string): VariableDecl | undefined {
  const { variables, persistent_variables: kept } = snapshot.manifest;
  return path.startsWith("persistent.") ? kept[path.slice("persistent.".length)] : variables[path];
}

/** What a variable is changed to where nobody said yet: counted on, promised, or set to what it starts as. */
function firstChange(type: VariableDecl["type"] | undefined, start: Json | undefined): string {
  if (type === "int" || type === "float") return "+= 1";
  if (type === "bool") return "= true";
  return `= ${JSON.stringify(start ?? "")}`;
}

/**
 * The directive that puts `item` into the script. A mask comes with a picture: the one on the stage, or else one that
 * is still to be chosen.
 */
export function sourceOf(studio: Studio, item: Item): string {
  const { key } = item;
  switch (item.kind) {
    case "character":
      return `@show ${key}${item.expression ? `/${item.expression}` : ""}`;
    case "variable": {
      const variable = declared(studio.snapshot(), key);
      return `@set ${key} ${firstChange(variable?.type, variable?.default)}`;
    }
    case "mask": {
      const shown = studio.hand.scenery();
      return setField(`@${shown?.kind ?? "bg"} ${shown?.key ?? "next_place"}`, "transition", following(key));
    }
    case "transition": {
      const shown = studio.hand.scenery();
      return setField(`@${shown?.kind ?? "bg"} ${shown?.key ?? "next_place"}`, "transition", through(key));
    }
    case "effect":
    case "particle":
      return `@fx ${key}`;
    case "animation": {
      const scene = studio.motion.scene();
      return `@animate ${(scene && spritesOf(scene)[0]?.id) ?? "camera"} ${key}`;
    }
    case "bgs":
      return `@bgs ${key} ${key}`;
    default:
      return `@${item.kind} ${key}`;
  }
}

/** The directive `source` with `item` in place of what it is about; `null` where the two have nothing in common. */
export function inPlaceOf(source: string, item: Item): string | null {
  const name = directiveName(source);
  const card = readCard(source);
  if (typeof card === "string") return null;
  const value = (key: string) => card.fields.find((field) => field.key === key)?.value ?? null;
  const written = (fields: { [key: string]: string | null }) =>
    Object.entries(fields).reduce((text, [key, to]) => (value(key) === to ? text : setField(text, key, to)), source);
  switch (item.kind) {
    case "character": {
      if (name !== "show") return null;
      const same = value("character") === item.key;
      if (same && item.expression === undefined) return null;
      return written({ character: item.key, expression: item.expression ?? null });
    }
    case "variable":
      return null;
    case "mask":
      return name === "bg" || name === "cg" ? written({ transition: following(item.key) }) : null;
    case "transition":
      return name === "bg" || name === "cg" ? written({ transition: through(item.key) }) : null;
    case "effect":
    case "particle":
      return name === "fx" ? written({ effect: item.key }) : null;
    case "animation":
      return name === "animate" ? written({ animation: item.key }) : null;
    case "bg":
    case "cg":
      if (name !== "bg" && name !== "cg") return null;
      if (name === item.kind && value("key") === item.key) return source;
      // The words were about the other picture.
      if (name === item.kind) return written({ key: item.key, description: null });
      return setField(`@${item.kind} ${item.key}`, "transition", value("transition"));
    case "prop":
      if (name !== "prop") return null;
      return value("key") === item.key ? source : written({ key: item.key, description: null });
    case "bgs":
      if (name !== "bgs") return null;
      return written({ key: item.key, ...(value("id") === value("key") ? { id: item.key } : {}) });
    case "bgm":
      if (name !== "bgm") return null;
      // Where it loops was about the other file.
      return value("key") === item.key ? source : written({ key: item.key, loop_start: null, loop_end: null });
    default:
      return name === item.kind ? written({ key: item.key }) : null;
  }
}

/** How something looks in the hand and in the lists. */
export interface Look {
  name: string;
  icon: IconName;
  /** A picture of it, where it has one. */
  shape?: "scene" | "face" | "thing";
  layers: Layer[];
  /** The color of whom it is about. */
  color?: string;
}

export function lookOf(studio: Studio, item: Item): Look {
  const { key } = item;
  if (item.kind === "variable") return { name: key, icon: "variable", layers: [] };
  if (item.kind === "animation") return { name: spaced(key), icon: "move", layers: [] };
  if (item.kind === "character") {
    const card = studio.character(key);
    const face = item.expression ?? (card ? usualFace(card) : "normal");
    const words = item.expression === undefined ? "" : ` ${spaced(item.expression)}`;
    return {
      name: `${card?.name ?? key}${words}`,
      icon: "person",
      shape: "face",
      layers: layersOf(studio, card, face),
      color: card?.theme_color,
    };
  }
  const file = studio.snapshot().assets.find((asset) => asset.kind === item.kind && asset.key === key)?.file;
  const pictured = item.kind === "bg" || item.kind === "cg" || item.kind === "mask" || item.kind === "prop";
  return {
    name: spaced(key),
    icon: FILES[item.kind].icon,
    ...(pictured ? { shape: item.kind === "prop" ? "thing" : "scene" } : {}),
    layers: pictured && file !== undefined ? [{ url: studio.url(file) }] : [],
  };
}

const VARIABLE = /\{\{([^}]*)\}\}/g;

/** A name of the script as words. What a variable says in it is in brackets: `hill_{{time}}` is `hill [time]`. */
export const spaced = (key: string): string => key.replaceAll(VARIABLE, "[$1]").replaceAll("_", " ");

/** Whether `key` can be what `name` means, which may have variables in it. */
export function fits(name: string, key: string): boolean {
  if (!name.includes("{{")) return name === key;
  const parts = name.replaceAll(VARIABLE, "\0").split("\0").map((part) => part.replaceAll(/[\\^$.*+?()[\]{}|]/g, "\\$&"));
  return new RegExp(`^${parts.join(".+")}$`).test(key);
}
