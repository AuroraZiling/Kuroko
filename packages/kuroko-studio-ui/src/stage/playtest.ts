import { type Accessor, Clipboard, lifecycle, signal } from "nsh";
import type { StudioPlaytest } from "kuroko/studio";

import type { Json, Problem, Range } from "../native/types";
import type { Studio } from "../studio";
import { complain, counted, say } from "../ui";
import { t, tn } from "../words";

type Said =
  | { event: "beat"; anchor: unknown; exact: boolean; barred: boolean; by_hand: boolean }
  | { event: "ended"; ok: boolean; code: number | null; log: string[] };

/** `preparing`: its program is put together. `leaving`: it was asked to close. */
export type PlaytestState = "off" | "preparing" | "running" | "leaving";

/**
 * The whole game in a program of its own, with its own screens and its real saves. Whatever happens in there, the
 * Studio only hears that it ended.
 */
export class Playtest {
  readonly #studio: Studio;
  readonly #state = signal<PlaytestState>("off");
  #running: StudioPlaytest | null = null;
  #ended: (() => void)[] = [];
  /** Takes back what was last said about a game. */
  #unsay: () => void = () => {};

  constructor(studio: Studio) {
    this.#studio = studio;
  }

  get state(): Accessor<PlaytestState> {
    return this.#state;
  }

  /** Starts the game, or starts it anew. With `here`, at the line at the caret. */
  async start(here = false): Promise<void> {
    const studio = this.#studio;
    if (this.#state() === "preparing") return;
    const caret = studio.caret();
    // The game is read from the disk.
    if (!studio.save()) {
      studio.comparing.recall();
      say({ kind: "problem", title: t("The game was not started"), detail: t("Some changes could not be saved.") });
      return;
    }
    this.#unsay();
    const anchor = here && caret ? studio.project.beatAt(caret.file, caret.at.line, caret.at.column) : null;
    await this.stop();
    this.#state.set("preparing");
    const doing = signal(t("Studio can be used meanwhile."));
    const ready = say({ title: t("Getting the game's own window ready"), detail: doing, lasting: true });
    try {
      const running = await studio.project.playtest(
        (what) => doing.set(what),
        (event) => this.#heard(event as Said),
      );
      const errors = running.errors as (Problem & { line?: number })[] | null;
      if (errors !== null && errors.length > 0) {
        this.#state.set("off");
        const [first] = errors;
        say({
          kind: "problem",
          title: tn(errors.length, "%{count} problem to solve before it can be played", "%{count} problems to solve before it can be played"),
          detail: first?.message,
        });
        return;
      }
      this.#running = running;
      this.#state.set("running");
      if (anchor !== null) running.send({ op: "jump", anchor });
    } catch (error) {
      this.#state.set("off");
      complain(t("The game was not started"), error);
    } finally {
      ready();
    }
  }

  /** Asks the game to close, and waits until it has. */
  stop(): Promise<void> {
    if (this.#running === null) return Promise.resolve();
    const gone = new Promise<void>((resolve) => this.#ended.push(resolve));
    this.#state.set("leaving");
    this.#running.stop();
    return gone;
  }

  /** Says when `files` have changes that a running game cannot take in. */
  outdated(files: readonly string[]): void {
    const [screens, assets] = ["ui/", "assets/"].map((folder) => files.some((file) => file.startsWith(folder)));
    if (this.#state() !== "running" || !(screens || assets)) return;
    this.#unsay();
    this.#unsay = say({
      title: screens ? t("The game's own screens changed") : t("Pictures or sounds were replaced"),
      detail: t("The game that is running still has the old ones."),
      action: { label: t("Start it anew"), run: () => void this.start() },
    });
  }

  /** Gives the running game the latest changes. */
  update(): void {
    if (this.#running === null || this.#state() !== "running") return;
    try {
      this.#studio.project.sendEdits(this.#running);
    } catch {
      // It is no game at the moment: the running one keeps what it has.
    }
  }

  /** Gives a variable of the running game another value. */
  set(name: string, value: Json): void {
    if (this.#state() === "running") this.#running?.send({ op: "set", name, value });
  }

  #heard(said: Said): void {
    if (said.event === "beat") {
      // Whoever plays in the other window finds the line here when they come back.
      if (said.anchor === null || lifecycle() === "active") return;
      const place = this.#studio.project.placeOf(said.anchor) as { file: string; range: Range } | null;
      if (place !== null) this.#studio.follow(place.file, place.range.start);
      return;
    }
    this.#running?.dispose();
    this.#running = null;
    this.#state.set("off");
    this.#unsay();
    for (const resolve of this.#ended.splice(0)) resolve();
    if (said.ok) return;
    this.#unsay = say({
      kind: "problem",
      title: said.code === null ? t("The game broke off") : t("The game broke off with code %{code}", { code: said.code }),
      detail: said.log.at(-1) ?? t("Nothing in the Studio was touched."),
      action:
        said.log.length > 0
          ? { label: t("Copy what it logged"), run: () => void Clipboard.writeText(said.log.join("\n")).catch(() => {}) }
          : undefined,
    });
  }
}
