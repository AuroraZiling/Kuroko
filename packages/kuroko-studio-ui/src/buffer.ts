import { type Accessor, batch, signal } from "nsh";

/** Who changed a text last: an editor takes in what others did, and leaves alone what it did itself. */
export type Origin = "source" | "visual" | "tool" | "disk";

/** A file as it is being edited. */
export class Buffer {
  readonly file: string;
  readonly #text;
  readonly #heard: (() => void)[] = [];
  /** Who made the text what it is. */
  origin: Origin = "disk";
  /** What the project says the text was taken from: an edit on top of a text that is replaced by now is a conflict. */
  version: number;
  /** The project has not been told of the text yet. */
  pending = false;
  /** Editors that work on a form of their own: each writes what it has not written yet. */
  readonly writers = new Set<() => void>();

  constructor(file: string, text: string, version: number) {
    this.file = file;
    this.version = version;
    this.#text = signal(text);
  }

  get text(): Accessor<string> {
    return this.#text;
  }

  /** Changes the text; whether it did. */
  write(text: string, origin: Origin): boolean {
    if (text === this.#text()) return false;
    this.origin = origin;
    // Editors hear of it before anything that follows the text, or one could write its older form over it.
    batch(() => {
      this.#text.set(text);
      for (const heard of [...this.#heard]) heard();
    });
    return true;
  }

  /** Takes in what the editors still hold. */
  collect(): void {
    for (const write of [...this.writers]) write();
  }

  /** Calls `heard` after each change, at once. */
  watch(heard: () => void): () => void {
    this.#heard.push(heard);
    return () => {
      const at = this.#heard.indexOf(heard);
      if (at >= 0) this.#heard.splice(at, 1);
    };
  }
}
