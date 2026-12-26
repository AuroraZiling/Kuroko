// What is looked for from anywhere, what was found, and which of that the writer is at. It is there when the finder is
// closed too: the keys go on from one thing to the next, and the way back to all of them stays open.

import { type Accessor, computed, keymap, signal } from "nsh";
import { follow } from "kuroko-player-ui";

import { type FileKind, FILES, type Item, SOUNDS, spaced } from "../library/items";
import type { Found, FoundKind } from "../native/types";
import type { Studio } from "../studio";
import { complain, type IconName } from "../ui";
import { pair, phrases } from "../wording";
import { t, tn, w } from "../words";
import { BACK, commandsOf, type Found as FoundCommand, LOCAL_KEYS, type Window } from "./commands";
import { once } from "./hints";

/** What a query begins with that is about one kind of thing. */
export type Sign = "" | "@" | "#" | ">" | "?";

/** How many of a kind show before the writer asks for the rest. */
const AT_FIRST = 8;
/** How many commands show beside what is found in the game. */
const FEW = 5;

/** A row of the finder. */
export type Row =
  | { is: "found"; id: string; group: string; found: Found }
  | { is: "command"; id: string; group: string; found: FoundCommand }
  /** Keys that do something only where they belong. */
  | { is: "keys"; id: string; group: string; keys: string; does: string }
  /** The rest of a kind. */
  | { is: "more"; id: string; group: string; count: number }
  /** A way to look for one kind of thing. */
  | { is: "way"; id: string; group: string; sign: Sign; name: string; about: string };

export const KINDS: { readonly [kind in FoundKind]: { icon: IconName; group: string } } = {
  scene: { icon: "scene", group: w("Scenes") },
  label: { icon: "label", group: w("Labels") },
  character: { icon: "person", group: w("Cast") },
  expression: { icon: "person", group: w("Expressions") },
  asset: { icon: "image", group: w("Assets") },
  animation: { icon: "move", group: w("Movements") },
  variable: { icon: "variable", group: w("Variables") },
  record: { icon: "book", group: w("Content") },
  use: { icon: "enter", group: w("Where it is used") },
  line: { icon: "speech", group: w("Script") },
  lore: { icon: "book", group: w("Notes") },
  glossary: { icon: "book", group: w("Glossary") },
  text: { icon: "languages", group: w("Translations") },
};

const WAYS: readonly { sign: Sign; name: string; about: string }[] = [
  { sign: "@", name: w("@ somebody"), about: w("Their card, their expressions and what they say") },
  { sign: "#", name: w("# a part of the story"), about: w("Scenes and labels") },
  { sign: ">", name: w("> a command"), about: w("Everything that can be done from here") },
  { sign: "?", name: w("? a shortcut"), about: w("Every key, and where it works") },
];

const words = (query: string) => query.trim().toLowerCase().split(/\s+/).filter(Boolean);

/** The thing as the lists of the library know it, for what can be looked at or heard. */
export function itemOf({ kind, key, asset }: Found): Item | null {
  if (kind === "asset") return { kind: asset as FileKind, key };
  if (kind === "animation" || kind === "variable" || kind === "character") return { kind, key };
  if (kind !== "expression") return null;
  const slash = key.indexOf("/");
  return { kind: "character", key: key.slice(0, slash), expression: key.slice(slash + 1) };
}

/** The place where the writer finds it again, whatever its number is by now. */
const placeOf = ({ kind, key, file, at, excerpt }: Found) => [kind, key, file, kind === "line" || kind === "use" ? `${at.line} ${excerpt}` : ""].join("|");

export class Finding {
  readonly #studio: Studio;
  readonly #window: () => Window;
  readonly open = signal(false);
  /** What is looked for. It stays when the finder is closed. */
  readonly query = signal("");
  /** The row that was at the caret of the list, or was opened last. */
  readonly chosen = signal<string | null>(null);
  readonly #found = signal<readonly Found[]>([]);
  /** The kinds of which all are shown. */
  readonly #whole = signal<readonly string[]>([]);
  /** What of it is open now; `null` once something else was looked for. */
  readonly #opened = signal<string | null>(null);
  readonly rows: Accessor<Row[]>;

  constructor(studio: Studio, window: () => Window) {
    this.#studio = studio;
    this.#window = window;
    this.rows = computed(() => (this.open() ? this.#rows() : []));
    // What is found is what is there now, also where something else changes it meanwhile.
    follow(
      () => this.open() && studio.revision(),
      (now) => now !== false && this.#look(),
    );
  }

  sign(): Sign {
    const first = this.query().trimStart()[0];
    return first === "@" || first === "#" || first === ">" || first === "?" ? first : "";
  }

  /** Opens the finder: as it was left, or for a kind of thing. */
  start(sign: Sign = ""): void {
    if (sign !== "") this.look(sign);
    // Commands are done once. Who opens the finder for something of the game does not look for one again.
    else if (this.sign() === ">" || this.sign() === "?") this.look("");
    this.open.set(true);
  }

  close(): void {
    this.open.set(false);
  }

  /** Looks for something else. */
  look(query: string): void {
    if (query === this.query()) return;
    this.query.set(query);
    this.chosen.set(null);
    this.#opened.set(null);
    this.#whole.set([]);
    this.#look();
  }

  /** Forgets what was looked for. */
  forget(): void {
    this.look("");
  }

  #look(): void {
    const sign = this.sign();
    if (this.query().trim() === "" || sign === ">" || sign === "?") return this.#found.set([]);
    try {
      this.#found.set(this.#studio.search(this.query()));
    } catch (error) {
      complain(t("The search did not work"), error);
    }
  }

  /** Shows all that was found of a kind. */
  widen(group: string): void {
    this.#whole.update((groups) => [...groups, group]);
  }

  #rows(): Row[] {
    const sign = this.sign();
    const wanted = words(sign === "" ? this.query() : this.query().trimStart().slice(1));
    if (sign === ">") return this.#commands(wanted);
    if (sign === "?") return this.#keys(wanted);
    if (wanted.length === 0 && sign === "") return WAYS.map(({ sign, name, about }) => ({ is: "way", id: `way ${sign}`, group: t("Only one kind of thing"), sign, name: t(name), about: t(about) }));
    const rows: Row[] = [];
    const seen = new Map<string, number>();
    for (const found of this.#found()) {
      const group = found.kind === "use" ? t("Where %{name} is used", { name: spaced(found.key) }) : t(KINDS[found.kind].group);
      const count = (seen.get(group) ?? 0) + 1;
      seen.set(group, count);
      if (count > AT_FIRST && !this.#whole().includes(group)) continue;
      rows.push({ is: "found", id: placeOf(found), group, found });
    }
    for (const [group, count] of seen) {
      if (count <= AT_FIRST || this.#whole().includes(group)) continue;
      const last = rows.findLastIndex((row) => row.group === group);
      rows.splice(last + 1, 0, { is: "more", id: `more ${group}`, group, count });
    }
    return sign === "" ? [...rows, ...this.#commands(wanted).slice(0, FEW).map((row) => ({ ...row, group: t("Commands") }))] : rows;
  }

  #commands(wanted: readonly string[]): Row[] {
    const ranked = commandsOf(this.#window()).flatMap((found) => {
      const name = found.name.toLowerCase();
      const said = `${name} ${found.family.name} ${found.command.about ?? ""}`.toLowerCase();
      if (!wanted.every((word) => said.includes(word))) return [];
      const best = wanted.length === 0 ? 0 : name.startsWith(wanted.join(" ")) ? 0 : wanted.every((word) => name.includes(word)) ? 1 : 2;
      return [{ best, found }];
    });
    // What is said in its name comes before what is only said about it.
    const best = Math.min(...ranked.map(({ best }) => best));
    const named = ranked.filter((row) => wanted.length === 0 || row.best < 2 || best === 2);
    if (wanted.length > 0) named.sort((one, other) => one.best - other.best);
    return named.map(({ found }) => ({ is: "command", id: found.id, group: wanted.length === 0 ? phrases([found.family.name, found.family.about]) : t("Commands"), found }));
  }

  /** Every key there is. What can be done from here is done from here too. */
  #keys(wanted: readonly string[]): Row[] {
    const fits = (...said: string[]) => wanted.every((word) => said.join(" ").toLowerCase().includes(word));
    const window: Row[] = commandsOf(this.#window())
      .filter(({ family, name, command }) => !family.local && command.keys !== undefined && fits(name, family.name, command.keys, keymap.label(command.keys)))
      .map((found) => ({ is: "command", id: found.id, group: t("Anywhere"), found }));
    const local: Row[] = LOCAL_KEYS.filter(({ where, keys, does }) => fits(t(where), t(does), keys, keymap.label(keys))).map(({ where, keys, does }) => ({
      is: "keys",
      id: `keys ${where} ${keys}`,
      group: t(where),
      keys,
      does: t(does),
    }));
    return [...window, ...local];
  }

  // One after the other

  /** What there is to go to, without the ways to it. */
  #places(): readonly Found[] {
    return this.#found();
  }

  /** Where in that the writer is, from 0. */
  at(): number {
    const opened = this.#opened();
    return opened === null ? -1 : this.#places().findIndex((found) => placeOf(found) === opened);
  }

  /** What is gone through, once one of it was opened: for the foot of the window. */
  going(): { query: string; at: number; count: number } | null {
    return this.#opened() === null || this.#places().length === 0 ? null : { query: this.query().trim(), at: this.at(), count: this.#places().length };
  }

  canStep(by: 1 | -1): boolean {
    if (this.#opened() === null) return false;
    const next = this.at() + by;
    return next >= 0 && next < this.#places().length;
  }

  /** On to the next of what was found, or to the one before. */
  step(by: 1 | -1): void {
    const before = this.at();
    // Something may have been written since: it is found as it is now.
    this.#look();
    const places = this.#places();
    // Where the one that was open is gone, its place in the list is taken by the one after it.
    const at = this.at();
    const next = places[at >= 0 ? at + by : by > 0 ? before : before - 1];
    if (next !== undefined) this.show(next);
  }

  /** Opens what was found, where it belongs. */
  show(found: Found): void {
    const studio = this.#studio;
    const { kind, key, file, at, asset } = found;
    this.#opened.set(placeOf(found));
    this.chosen.set(placeOf(found));
    switch (kind) {
      case "scene":
        return studio.openScene(file!);
      case "expression":
        return studio.openPerson(key.split("/")[0]!);
      case "asset": {
        const heard = (SOUNDS as readonly string[]).includes(asset!);
        if (file !== null && (asset === "font" || asset === "ui")) return studio.openLook("theme");
        studio.library.seek(heard ? "sound" : "pictures", `${asset}/${key}`);
        return studio.open(heard ? "sound" : "pictures");
      }
      case "animation":
        return studio.jump(() => studio.motion.open(key));
      case "variable":
        studio.library.seek("variables", `variable/${key}`);
        return studio.open("variables");
      case "text":
        studio.library.seek("texts", `${found.language}/${key}`);
        return studio.openTongue({ part: "texts", tag: found.language! });
      default: {
        const writing = studio.view() === "write";
        studio.go(file!, at);
        if (!writing || !studio.canTurn(false)) return;
        once("back", { title: t("The way back is one key"), detail: t("%{keys} leads to the line you were at, with the caret where it was.", { keys: keymap.label(BACK) }) });
        return;
      }
    }
  }
}

/** What Enter does with a row, and where that leads. */
export function doesOf(row: Row): string {
  if (row.is === "way") return t("Look for that");
  if (row.is === "more") return t("Show all of them");
  if (row.is === "keys") return t("Only there");
  if (row.is === "command") return row.found.command.disabled ? t("Not from here") : row.found.name;
  const { kind, asset, language } = row.found;
  switch (kind) {
    case "asset":
      return (SOUNDS as readonly string[]).includes(asset!) ? t("Show it in %{place}", { place: pair(t("Bible"), t("Sound")) }) : t("Show it in %{place}", { place: pair(t("Bible"), t("Pictures")) });
    case "character":
    case "expression":
      return t("Open their card");
    case "animation":
      return t("Open it below the stage");
    case "variable":
      return t("Show it in %{place}", { place: pair(t("Bible"), t("Variables")) });
    case "record":
      return t("Open the record");
    case "lore":
    case "glossary":
      return t("Open the page");
    case "text":
      return t("Open the translation into %{language}", { language: language ?? "" });
    default:
      return t("Go to it in the script");
  }
}

/** What is said about something that was found, in a line of its own. */
export function aboutOf(found: Found): string {
  const { kind, key, title, file, at, asset, uses, language } = found;
  const line = t("line %{line}", { line: at.line + 1 });
  switch (kind) {
    case "scene":
      return file ?? "";
    case "label":
      return phrases([found.excerpt, title === key ? null : `#${key}`]);
    case "character":
      return phrases([key, found.excerpt]);
    case "expression":
      return key;
    case "asset":
      return phrases([t(FILES[asset as FileKind].one), file ?? t("still to be made"), used(uses)]);
    case "animation":
      return `animations/${key}.yaml`;
    case "record":
      return phrases([found.excerpt, used(uses)]);
    case "variable":
      return used(uses);
    case "use":
      return phrases([title, line]);
    case "text":
      return phrases([language, title]);
    case "line":
      return [title, `${file}`, line].filter(Boolean).join(" · ");
    default:
      return [title, file].filter(Boolean).join(" · ");
  }
}

const used = (uses: number | undefined) => (uses === undefined || uses === 0 ? t("used nowhere") : tn(uses, "used at 1 place", "used at %{count} places"));
