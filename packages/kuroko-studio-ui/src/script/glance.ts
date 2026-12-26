// What a directive says at a glance: a few words, and a picture where it has one.

import type { Layer } from "kuroko-player-ui";

import type { AssetKind, Card, CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import type { IconName } from "../ui";
import { layersOf, usualFace } from "../library/faces";
import { fits, spaced } from "../library/items";
import { listed, pair, phrases } from "../wording";
import { t, w } from "../words";
import { callNamed } from "./asking";
import { conditionWords, unquoted } from "./conditions";
import { calledLabel, directiveTitle, readCard, sourceIcon } from "./directives";

export interface Glance {
  icon: IconName;
  words: string;
  /** A picture of it: the background, a face with its layers, or a thing. */
  picture?: { kind: "scene" | "face" | "thing"; layers: Layer[] };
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

const change = (value: (key: string) => string): string => changeWords(value("var"), value("op"), value("value"));

/** What a `@set` or a `@local` does: `affection.rin +2`. */
export function changeWords(name: string, op: string, to: string): string {
  if (op === "+=") return `${name} +${to}`;
  if (op === "-=") return `${name} −${to}`;
  if (op === "*=") return `${name} × ${to}`;
  if (to === "true" || to === "false") return `${name}: ${to === "true" ? t("yes") : t("no")}`;
  return `${name}: ${unquoted(to) ?? to}`;
}

const STOPPED: { [channel: string]: string } = { bgm: w("music"), bgs: w("ambience"), voice: w("voice"), all: w("all sound") };
const MODES: { [mode: string]: string } = { adv: w("text in a box"), nvl: w("text on a page"), nvl_clear: w("a new page"), bubble: w("speech bubbles"), chat: w("messages on a phone") };

function wordsOf(studio: Studio, card: Card): string {
  const value = (key: string) => card.fields.find((field) => field.key === key)?.value ?? "";
  const on = (key: string) => value(key) === "true";
  const who = () => (value("character") === "all" ? t("Everyone") : (characterOf(studio, value("character"))?.name ?? value("character")));
  const what = (subject: string) => {
    if (subject === "camera") return t("Camera");
    return subject.startsWith("prop:") ? spaced(subject.slice("prop:".length)) : (characterOf(studio, subject)?.name ?? subject);
  };
  const some = (...parts: string[]) => parts.filter((part) => part !== "").join(" ");
  switch (card.name) {
    case "show": {
      const dress = [value("outfit"), value("pose")].filter((part) => part !== "").map(spaced);
      return some(who(), spaced(value("expression")), dress.length === 0 ? "" : `(${listed(dress)})`);
    }
    case "prop":
      if (!on("clear")) return spaced(value("key"));
      return value("key") === "all" ? t("every prop leaves") : t("%{name} leaves", { name: spaced(value("key")) });
    case "move":
      return some(who(), value("at") === "" ? "" : t("to %{place}", { place: value("at").startsWith("(") ? t("a point") : spaced(value("at")) }));
    case "hide":
      return value("character") === "all" ? t("everyone leaves") : t("%{name} leaves", { name: who() });
    case "camera": {
      if (on("reset")) return t("camera back");
      const parts = [
        value("zoom") && t("zoom %{zoom}", { zoom: value("zoom") }),
        value("pan") && t("pan"),
        value("roll") && t("lean"),
        value("shake") && t("shake"),
      ];
      return phrases(parts) || t("camera");
    }
    case "animate":
      return value("animation") === "stop" ? t("%{what} stands still", { what: what(value("on")) }) : pair(what(value("on")), spaced(value("animation")));
    case "fx": {
      const where = value("on") === "" ? "" : t("on %{what}", { what: what(value("on")) });
      return some(spaced(value("effect")), where, on("clear") ? t("off") : "");
    }
    case "stop": {
      const [channel = "", name] = value("target").split(":");
      return some(name ? spaced(name) : t(STOPPED[channel] ?? channel), t("off"));
    }
    case "bgs":
      return spaced(value("key"));
    case "mode":
      return t(MODES[value("mode")] ?? value("mode"));
    case "hud":
      return value("visible") === "show" ? t("HUD on") : t("HUD off");
    case "wait":
      return t("wait %{duration}", { duration: value("duration") });
    case "set":
    case "local":
      return change(value);
    case "random":
      return t("%{var}: %{low} to %{high}, by chance", { var: value("var"), low: value("low"), high: value("high") });
    case "return":
      return value("value") ? t("back with %{value}", { value: value("value") }) : t("back");
    case "call": {
      if (value("target").includes("#")) return labelTitle(studio, value("target")).title;
      const target = callNamed(value("target"))?.name ?? value("target").replace(/^\w+:/, "");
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
      if (given.length > 0) return pair(directiveTitle(card.name), listed(given.map((field) => spaced(field.value!))));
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
    ...(file && shape ? { picture: { kind: shape, layers: [{ url: studio.url(file.file) }] } } : {}),
  };
}

