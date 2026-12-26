// What the script says about a sound: how it repeats, and whose voice it is.

import type { AssetPlace, AssetUses } from "../native/types";
import { plain } from "../stage/aim";
import type { Studio } from "../studio";
import type { Item } from "./items";
import type { Hearing, Loop } from "./listener";

/** What is heard and not seen. */
export const HEARD: readonly string[] = ["bgm", "bgs", "se", "voice"];
/** What goes on until something ends it, as it does in the game. */
const ENDLESS: readonly string[] = ["bgm", "bgs"];

/** Where it repeats, as this line of the script says; `null` where it says nothing. */
export function loopIn(line: string): Loop | null {
  const at = (key: string) => {
    const found = new RegExp(`\\b${key}\\s*=\\s*"?([\\d.]+)`).exec(line)?.[1];
    return found === undefined ? null : Number(found);
  };
  const [start, end] = [at("loop_start"), at("loop_end")];
  return start === null && end === null ? null : { start: start ?? 0, end };
}

/** The places that come to an asset, saved or not. */
export const usesOfAsset = (studio: Studio, kind: string, key: string): AssetUses => studio.project.assetUses(kind, key) as unknown as AssetUses;

/** The sound of the game that is in `file`. */
export const soundIn = (studio: Studio, file: string) => studio.snapshot().assets.find((asset) => asset.file === file && HEARD.includes(asset.kind ?? ""));

/** Plays a sound as the game does, or stops it. `line` is the one of the script it is played from. */
export function hear(studio: Studio, item: Item, { again = false, line, among }: { again?: boolean; line?: string; among?: () => readonly Item[] } = {}): boolean {
  const { listener } = studio;
  const file = fileOf(studio, item);
  if (file === null) return false;
  if (listener.heard() === file && !again) {
    listener.stop();
    return true;
  }
  const told = line === undefined ? null : loopIn(line);
  // The first place that says how it goes on is as good as any.
  const loop = told ?? (item.kind === "bgm" && line === undefined ? firstLoop(usesOfAsset(studio, item.kind, item.key).places) : null);
  const hearing: Hearing = { repeats: ENDLESS.includes(item.kind), loop };
  if (among !== undefined) hearing.among = () => among().flatMap((other) => fileOf(studio, other) ?? []);
  listener.play(file, hearing);
  return true;
}

export const fileOf = (studio: Studio, { kind, key }: Item): string | null =>
  studio.snapshot().assets.find((asset) => asset.kind === kind && asset.key === key)?.file ?? null;

function firstLoop(places: readonly AssetPlace[]): Loop | null {
  for (const { words } of places) {
    const loop = words === null || words === undefined ? null : loopIn(words);
    if (loop !== null) return loop;
  }
  return null;
}

/** Who says a line of the script, and what. */
export function saidIn(line: string): { who: string | null; words: string } {
  const [, who, words] = /^\*\*([^*]+)\*\*\s*(?:\([^)]*\))?\s*[:：]?\s*(.*)$/.exec(line.trim()) ?? [];
  return { who: who?.replace(/[:：]$/, "") ?? null, words: plain(words ?? line) };
}

/** The line a voice belongs to. */
export function voiced(studio: Studio, key: string): { who: string | null; words: string; file: string; line: number } | null {
  for (const { file, line, words } of usesOfAsset(studio, "voice", key).places) {
    if (file !== null && words) return { ...saidIn(words), file, line };
  }
  return null;
}
