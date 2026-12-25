// Which parts of the story somebody looks for on the map.

import type { Flow, Part, Way } from "../native/types";

export type Kind = "all" | "endings" | "unreached" | "broken";

/** Whether a part is one of those `kind` is for. */
function belongs(flow: Flow, part: Part, index: number, kind: Kind): boolean {
  if (kind === "endings") return part.endings.length > 0;
  if (kind === "unreached") return !part.reachable;
  return kind === "all" || flow.ways.some((way) => way.from === index && way.to === null);
}

/** What a part can be found by: its names, how it begins, what can be chosen in it, and how the story ends there. */
function wordsOf(part: Part, ways: readonly Way[]): string {
  const options = ways.flatMap((way) => [way.option ?? "", way.to === null ? way.target : ""]);
  return [part.title, part.id, part.scene, part.said?.name ?? "", part.said?.words ?? "", ...part.endings, ...options].join("\n").toLowerCase();
}

/** How many parts are of a kind. */
export const countOf = (flow: Flow, kind: Kind): number => flow.parts.filter((part, index) => belongs(flow, part, index, kind)).length;

/** The parts that are looked for, in the order of the story; `null` while nothing is. */
export function foundIn(flow: Flow, kind: Kind, query: string): string[] | null {
  const wanted = query.trim().toLowerCase();
  if (kind === "all" && wanted === "") return null;
  const found = flow.parts.filter((part, index) => {
    if (!belongs(flow, part, index, kind)) return false;
    return wanted === "" || wordsOf(part, flow.ways.filter((way) => way.from === index)).includes(wanted);
  });
  return found.sort((a, b) => a.x - b.x || a.y - b.y).map((part) => part.id);
}
