// What a directive says at a glance: a few words, and a picture where it has one.

import type { AssetKind, Card, CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import type { IconName } from "../ui";
import { layersOf, usualFace } from "../library/faces";
import { fits, spaced } from "../library/items";
import { conditionWords, unquoted } from "./conditions";
import { calledLabel, directiveTitle, readCard, sourceIcon } from "./directives";

export interface Glance {
  icon: IconName;
  words: string;
  /** A picture of it: the background, a face with its layers, or a thing. */
  picture?: { kind: "scene" | "face" | "thing"; layers: string[] };
  /** The color of whom it is about. */
  color?: string;
  /** Its file is still to be made. */
  missing?: boolean;
  /** It is not written as it should be. */
  wrong?: boolean;
}

/** The character a script means by a name. */
export function characterOf(studio: Studio, name: string): CharacterCard | undefined {
  return studio.snapshot().characters.find((card) => [card.id, card.name, ...card.aliases].includes(name));
}

/** What a label is called. */
export function labelTitle(studio: Studio, target: string): { title: string; known: boolean } {
  const [scene = "", id = ""] = target.split("#");
  const { scenes } = studio.snapshot();
  const file = studio.scene();
  const where = scenes.find((other) => (scene === "" ? other.file === file : other.id === scene));
  const label = where?.labels.find((other) => other.id === id);
  return { title: label?.title ?? spaced(id), known: label !== undefined };
}

/** What a `@set` or a `@local` does: `affection.rin +2`. */
function change(value: (key: string) => string): string {
  const [name, op, to] = [value("var"), value("op"), value("value")];
  if (op === "+=") return `${name} +${to}`;
  if (op === "-=") return `${name} −${to}`;
  if (op === "*=") return `${name} × ${to}`;
  if (to === "true" || to === "false") return `${name}: ${to === "true" ? "yes" : "no"}`;
  return `${name}: ${unquoted(to) ?? to}`;
}

const STOPPED: { [channel: string]: string } = { bgm: "music", bgs: "ambience", voice: "voice", all: "all sound" };
const MODES: { [mode: string]: string } = { adv: "text in a box", nvl: "text on a page", nvl_clear: "a new page", bubble: "speech bubbles", chat: "messages on a phone" };

function wordsOf(studio: Studio, card: Card): string {
  const value = (key: string) => card.fields.find((field) => field.key === key)?.value ?? "";
  const on = (key: string) => value(key) === "true";
  const who = () => (value("character") === "all" ? "Everyone" : (characterOf(studio, value("character"))?.name ?? value("character")));
  const what = (subject: string) => {
    if (subject === "camera") return "Camera";
    return subject.startsWith("prop:") ? spaced(subject.slice("prop:".length)) : (characterOf(studio, subject)?.name ?? subject);
  };
  const some = (...parts: string[]) => parts.filter((part) => part !== "").join(" ");
  switch (card.name) {
    case "show": {
      const dress = [value("outfit"), value("pose")].filter((part) => part !== "").map(spaced);
      return some(who(), spaced(value("expression")), dress.length === 0 ? "" : `(${dress.join(", ")})`);
    }
    case "prop":
      if (!on("clear")) return spaced(value("key"));
      return value("key") === "all" ? "every prop leaves" : `${spaced(value("key"))} leaves`;
    case "move":
      return some(who(), value("at") === "" ? "" : `to ${value("at").startsWith("(") ? "a point" : spaced(value("at"))}`);
    case "hide":
      return value("character") === "all" ? "everyone leaves" : `${who()} leaves`;
    case "camera": {
      if (on("reset")) return "camera back";
      const parts = [
        value("zoom") && `zoom ${value("zoom")}`,
        value("pan") && "pan",
        value("shake") && "shake",
      ].filter(Boolean);
      return parts.join(", ") || "camera";
    }
    case "animate":
      return value("animation") === "stop" ? `${what(value("on"))} stands still` : `${what(value("on"))}: ${spaced(value("animation"))}`;
    case "fx": {
      const where = value("on") === "" ? "" : `on ${what(value("on"))}`;
      return some(spaced(value("effect")), where, on("clear") ? "off" : "");
    }
    case "stop": {
      const [channel = "", name] = value("target").split(":");
      return some(name ? spaced(name) : (STOPPED[channel] ?? channel), "off");
    }
    case "bgs":
      return spaced(value("key"));
    case "mode":
      return MODES[value("mode")] ?? value("mode");
    case "hud":
      return value("visible") === "show" ? "HUD on" : "HUD off";
    case "wait":
      return `wait ${value("duration")}`;
    case "set":
    case "local":
      return change(value);
    case "random":
      return `${value("var")}: ${value("low")} to ${value("high")}, by chance`;
    case "return":
      return value("value") ? `back with ${value("value")}` : "back";
    case "call": {
      if (value("target").includes("#")) return labelTitle(studio, value("target")).title;
      const target = value("target").replace(/^\w+:/, "");
      return value("bind") ? `${target} → ${value("bind")}` : target;
    }
    case "jump":
      return labelTitle(studio, value("label")).title;
    case "ending":
      return value("title") || spaced(value("id"));
    case "if":
    case "elif":
      return conditionWords(value("condition"));
    default: {
      const given = card.fields.filter((field) => field.kind === "param" && field.value !== null);
      if (given.length > 0) return `${directiveTitle(card.name)}: ${given.map((field) => spaced(field.value!)).join(", ")}`;
      const main = card.fields.find((field) => field.required && field.value !== null);
      return main ? spaced(main.value!) : directiveTitle(card.name);
    }
  }
}

/** The file a directive is about. */
function assetOf(card: Card): { kind: AssetKind; key: string } | null {
  const field = card.fields.find(({ kind }) => kind === "asset");
  return field?.kind === "asset" && field.value ? { kind: field.asset, key: field.value } : null;
}

export function glance(studio: Studio, source: string): Glance {
  const icon = sourceIcon(source);
  const card = readCard(source);
  if (typeof card === "string") return { icon, words: source.trim() || "@", wrong: true };
  const words = wordsOf(studio, card) || directiveTitle(card.name);
  if (card.name === "show") {
    const value = (key: string) => card.fields.find((field) => field.key === key)?.value ?? "";
    const who = characterOf(studio, value("character"));
    /** The one that is written, or the first that it can be. */
    const meant = (written: string, known: readonly string[] = []) =>
      written.includes("{{") ? known.find((key) => fits(written, key)) : written || undefined;
    const face = who && (meant(value("expression"), Object.keys(who.sprites)) ?? usualFace(who));
    const dress = { outfit: meant(value("outfit"), who?.outfits), pose: meant(value("pose"), who?.poses) };
    const layers = layersOf(studio, who, face ?? "", dress);
    const picture = layers.length > 0 ? { picture: { kind: "face" as const, layers } } : {};
    return { icon, words, color: who?.theme_color, missing: layers.length === 0, wrong: who === undefined, ...picture };
  }
  const asset = assetOf(card);
  if (asset === null) {
    const label = card.name === "jump" ? (card.fields[0]!.value ?? "") : calledLabel(source);
    const lost = label !== null && !labelTitle(studio, label).known;
    return { icon, words, wrong: lost };
  }
  const { assets, unresolved } = studio.snapshot();
  const file = assets.find(({ kind, key }) => kind === asset.kind && fits(asset.key, key));
  const shape = asset.kind === "bg" || asset.kind === "cg" ? "scene" : asset.kind === "prop" ? "thing" : null;
  return {
    icon,
    words,
    missing: unresolved.some(({ kind, key }) => kind === asset.kind && key === asset.key),
    ...(file && shape ? { picture: { kind: shape, layers: [studio.url(file.file)] } } : {}),
  };
}

