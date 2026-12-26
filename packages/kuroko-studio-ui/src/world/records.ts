// The content of a game's own screens: what a record looks like, and where in the script one is asked for.

import type { Layer } from "kuroko-player-ui";

import { literal, setField } from "../native/script";
import type { Collection, ContentRecord, OwnArg, OwnCall } from "../native/types";
import type { Caret, Studio } from "../studio";
import { heading } from "../script/asking";
import { callOf, readCard } from "../script/directives";
import { change, passage, type Passage } from "../script/passage";
import { complain, say } from "../ui";
import { t } from "../words";

/** What a collection is called. */
export const collectionTitle = ({ title, name }: Collection): string => title ?? heading(name);

/** The picture of a record; none for one that is still to be made. */
export function pictureOf(studio: Studio, collection: Collection, record: ContentRecord): Layer[] {
  const field = collection.fields.find(({ name }) => name === collection.display.thumbnail);
  const key = field === undefined ? undefined : record.values[field.name];
  const file = studio.snapshot().assets.find((asset) => asset.kind === field?.kind && asset.key === key)?.file;
  return file === undefined ? [] : [{ url: studio.url(file) }];
}

/** Whether a record has these words in its id or in something that it says. */
export function says(collection: Collection, { id, values }: ContentRecord, words: string): boolean {
  const wanted = words.trim().toLowerCase();
  const texts = collection.fields.map(({ name }) => values[name]).filter((value): value is string => typeof value === "string");
  return wanted === "" || [id, ...texts].some((text) => text.toLowerCase().includes(wanted));
}

/** Gives a record the place before it or after it. */
export function move(studio: Studio, { name, records }: Collection, id: string, by: 1 | -1): void {
  const ids = records.map((record) => record.id);
  const at = ids.indexOf(id);
  if (at === -1 || ids[at + by] === undefined) return;
  ids.splice(at, 1);
  ids.splice(at + by, 0, id);
  studio.arrangeRecords(name, ids);
}

/** Asks before a record goes that something still names. */
export function remove(studio: Studio, collection: string, { id, title }: ContentRecord): void {
  const { places } = studio.recordUses(collection, id);
  if (places.length === 0) return void studio.removeRecord(collection, id);
  studio.question.set({
    title: t("Remove %{name}?", { name: title }),
    message: `${t("These still name it, and will not work without it:")}\n${placesTold(studio, places)}`,
    action: t("Remove"),
    cancel: t("Cancel"),
    mine: () => void studio.removeRecord(collection, id),
  });
}

/** How many places a question names one by one. */
const TOLD = 6;

/** Places by what they are part of, one in a line. */
export function placesTold(studio: Studio, places: readonly { file: string; line: number }[]): string {
  const told = places.slice(0, TOLD).map(({ file, line }) => t("%{place}, line %{line}", { place: partOf(studio, file), line: line + 1 }));
  return [...told, ...(places.length > TOLD ? [t("and %{count} more", { count: places.length - TOLD })] : [])].join("\n");
}

/** What people know a file of the game by. */
export function partOf(studio: Studio, file: string): string {
  const { scenes, collections } = studio.snapshot();
  const records = collections.flatMap(({ records }) => records);
  return scenes.find((scene) => scene.file === file)?.title ?? records.find((record) => record.file === file)?.title ?? file;
}

// Where one is asked for

/** Something in the script that takes a record. */
export interface Opening {
  at: Passage;
  caret: Caret;
  call: OwnCall;
  arg: OwnArg;
}

const takes = (arg: OwnArg, collection: string) => (arg.type === "ref" && arg.collection === collection) || arg.items?.collection === collection;

/** Whether any screen asks for a record of this collection. Others show all of it. */
export const isAsked = (studio: Studio, collection: string): boolean =>
  studio.snapshot().calls.some(({ args }) => args.some((arg) => takes(arg, collection)));

/** The card at the caret of the script that takes a record of this collection. */
export function openingFor(studio: Studio, collection: string): Opening | null {
  const caret = studio.scriptCaret();
  const at = caret && passage(studio, caret);
  const call = at ? callOf(String(at.block.attrs?.["source"] ?? "")) : null;
  const arg = call?.args.find((arg) => takes(arg, collection));
  return at && caret && call && arg ? { at, caret, call, arg } : null;
}

/** Has the card at the caret of the script show this record, or show it too. The record itself stays as it is. */
export function useHere(studio: Studio, collection: string, id: string): void {
  // Both may have changed since they were looked at.
  studio.readDisk();
  const opening = openingFor(studio, collection);
  if (studio.recordOf(collection, id) === null || opening === null) {
    say({
      kind: "problem",
      title: t("Nothing was written"),
      detail: opening === null ? t("The card that was at the caret is not there anymore.") : t("The game has no %{id} anymore.", { id }),
    });
    return;
  }
  const { at, caret, arg } = opening;
  const source = String(at.block.attrs?.["source"]);
  const card = readCard(source);
  const now = typeof card === "string" ? undefined : card.fields.find(({ key }) => key === `arg:${arg.name}`);
  const before = now?.kind === "arg" && Array.isArray(now.literal) ? now.literal : [];
  try {
    const next = setField(source, `arg:${arg.name}`, literal(arg.type === "list" ? [...before, id] : id));
    studio.toPlace(caret, () => change(studio, at, { source: next }));
  } catch (error) {
    complain(t("That does not go there"), error);
  }
}
