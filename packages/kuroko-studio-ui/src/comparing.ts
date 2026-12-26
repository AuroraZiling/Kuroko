// Two versions of a file: which conflicts the writer is told of, and the comparison that is open.

import { type Accessor, batch, type Signal, signal } from "nsh";

import type { Compared, Kept, Outcome } from "./native/types";
import type { Studio } from "./studio";
import { type Notice, say } from "./ui";
import { t } from "./words";

/** What is compared: a file that another program changed too, or one with a version of it that was kept. */
export interface Comparison {
  file: string;
  /** The name of the kept version in `.cache/recovered`; `null` for a conflict. */
  copy: string | null;
  compared: Compared;
}

const nameOf = (kept: string) => kept.slice(kept.lastIndexOf("/") + 1);

/**
 * Nothing is decided but in the comparison, and only about what it shows: when there is a newer version by then, that one
 * has to be looked at first.
 */
export class Comparing {
  readonly #studio: Studio;
  readonly #open = signal<Comparison | null>(null);
  readonly #late = signal(false);
  /** The conflicts that the writer will see to later. */
  readonly #postponed = signal<readonly string[]>([]);
  /** Whether the list of what was kept is open. */
  readonly listing: Signal<boolean> = signal(false);
  /** The list was open before the comparison. */
  #listed = false;
  /** Takes the last notice about versions away, which offers a look at them. */
  #hush: () => void = () => {};

  constructor(studio: Studio) {
    this.#studio = studio;
  }

  /** Says something about versions, in place of what was said of others. */
  tell(notice: Notice): void {
    this.hush();
    this.#hush = say(notice);
  }

  /** What was said is over: the game is closed, or its versions are looked at. */
  hush(): void {
    this.#hush();
    this.#hush = () => {};
  }

  /** What is compared; `null` while nothing is. */
  get open(): Accessor<Comparison | null> {
    return this.#open;
  }

  /** Whether there is a newer version than the one that is shown. */
  get late(): Accessor<boolean> {
    return this.#late;
  }

  /** The files in conflict that the writer has not put off. */
  waiting(): readonly string[] {
    const later = this.#postponed();
    return this.#studio.snapshot().conflicts.filter((file) => !later.includes(file));
  }

  /** Shows both versions of a file that another program changed too. */
  show(file: string): void {
    const compared = this.#studio.compare(file);
    this.#set(compared === null ? null : { file, copy: null, compared });
  }

  /** Shows a kept version beside what is there now. */
  showKept(copy: string, file: string): void {
    // Which of two is the one of now has to be clear before a third is brought back.
    if (this.#studio.snapshot().conflicts.includes(file)) return this.show(file);
    const compared = this.#studio.compareKept(copy, file);
    if (compared === null) return;
    this.#listed = this.#listed || this.listing();
    this.listing.set(false);
    this.#set({ file, copy, compared });
  }

  /** Shows both as they are now. */
  renew(): void {
    const now = this.#open();
    if (now === null) return;
    if (now.copy === null) this.show(now.file);
    else this.showKept(now.copy, now.file);
  }

  /** The game is another one: is this still what there is? */
  check(): void {
    const now = this.#open();
    if (now === null) return;
    if (now.copy === null && !this.#studio.snapshot().conflicts.includes(now.file)) {
      this.close();
      this.tell({ title: t("%{file} is the same on both sides now", { file: now.file }) });
      return;
    }
    try {
      this.#late.set(this.#studio.project.seen(now.file, now.copy) !== now.compared.seen);
    } catch {
      // Another program is at it. Whatever is decided is held against the disk once more.
    }
  }

  /** Nothing is decided. A conflict stays one, and its notice stays. */
  close(): void {
    this.#set(null);
    if (this.#listed) this.listing.set(true);
    this.#listed = false;
  }

  /** The writer sees to it later: nothing is written, and the notice is gone until there is something new. */
  postpone(file: string): void {
    this.#postponed.update((files) => [...files.filter((other) => other !== file), file]);
    if (this.#open()?.file === file) this.close();
  }

  /** Tells of the conflicts that were put off again, as something waits for them. */
  recall(): void {
    this.#postponed.set([]);
  }

  /** Other programs wrote these files again. */
  news(files: readonly string[]): void {
    if (files.length > 0) this.#postponed.update((later) => later.filter((file) => !files.includes(file)));
  }

  /** What is in conflict now: another one of a file that was settled is not put off yet. */
  prune(conflicts: readonly string[]): void {
    if (this.#postponed().some((file) => !conflicts.includes(file))) this.#postponed.update((later) => later.filter((file) => conflicts.includes(file)));
  }

  /** Keeps the version of the writer (`mine`), or the one on disk. */
  decide(mine: boolean): void {
    const now = this.#open();
    if (now === null) return;
    const outcome = this.#studio.resolve(now.file, mine, now.compared.seen);
    this.#over(now, outcome, mine ? t("Your version of %{file} is saved", { file: now.file }) : t("%{file} is as the other program wrote it", { file: now.file }));
  }

  /** Puts the kept version into the place of the file. */
  putBack(): void {
    const now = this.#open();
    if (now === null || now.copy === null) return;
    const outcome = this.#studio.putBack(now.copy, now.file, now.compared.seen);
    this.#over(now, outcome, t("%{file} is back as it was kept", { file: now.file }));
  }

  #over(now: Comparison, outcome: Outcome | null, title: string): void {
    if (outcome === null) return;
    if (outcome.moved) {
      this.#late.set(true);
      return;
    }
    this.#listed = false;
    this.close();
    const { kept } = outcome;
    this.tell({
      kind: "done",
      title,
      detail: kept === null ? undefined : t("The other version is in %{kept}", { kept }),
      ...(kept === null ? {} : { action: { label: t("Look at the other version"), run: () => this.showKept(nameOf(kept), now.file) } }),
    });
  }

  #set(comparison: Comparison | null): void {
    if (comparison !== null) this.hush();
    batch(() => {
      this.#open.set(comparison);
      this.#late.set(false);
    });
  }

  /** What was kept, the latest first. */
  kept(): Kept[] {
    return this.#studio.ask<Kept[]>((project) => project.keptVersions());
  }
}
