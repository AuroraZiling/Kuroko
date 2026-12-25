import type { ViewRef } from "nsh";
import type { WindowRef } from "nsh/desktop";

import type { Position } from "./native/types";
import { remember, settings } from "./settings";
import type { Play } from "./stage/play";
import type { Rehearsal } from "./stage/rehearsal";
import type { Studio } from "./studio";
import { say } from "./ui";
import { t } from "./words";

/** A place as agents name it: `Place` of `kuroko_tools::live`. */
interface Place {
  scene: string;
  label?: string;
  line?: number;
  beat?: string;
}

/** What an agent's tool asks: `Ask` of `kuroko_tools::live`, with what its answer is given with. */
type Question = { id: number } & ({ ask: "focus" } | ({ ask: "jump" } & Place) | { ask: "capture"; show: "stage" | "words" | "window"; width?: number } | { ask: "reload" });


/**
 * Answers what agents ask about this window through `kuroko-mcp`. They edit the game's files by themselves; here they
 * see what the author sees, and can lead them to a place.
 */
export class Agents {
  readonly #studio: Studio;
  readonly #rehearsal: Rehearsal;
  readonly #play: Play;
  readonly #window: WindowRef;
  /** The author was told that somebody else turns the pages. */
  #introduced = false;

  constructor(studio: Studio, rehearsal: Rehearsal, play: Play, window: WindowRef) {
    this.#studio = studio;
    this.#rehearsal = rehearsal;
    this.#play = play;
    this.#window = window;
  }

  /** Listens until the game is closed. */
  async attend(): Promise<void> {
    const { project } = this.#studio;
    try {
      await project.attend((question) => void this.#answer(question as unknown as Question));
    } catch (error) {
      // Studio works without it.
      console.warn("agents cannot reach this window:", error);
    }
  }

  async #answer(question: Question): Promise<void> {
    const { project } = this.#studio;
    try {
      project.answer(question.id, (await this.#find(question)) as never, null);
    } catch (error) {
      project.answer(question.id, null, error instanceof Error ? error.message : String(error));
    }
  }

  async #find(question: Question): Promise<unknown> {
    switch (question.ask) {
      case "focus":
        return this.#focus();
      case "jump":
        return this.#jump(question);
      case "capture":
        return this.#capture(question.show, question.width);
      case "reload":
        return this.#studio.readDisk();
    }
  }

  #focus(): unknown {
    const studio = this.#studio;
    studio.settle();
    const { unsaved, conflicts, manifest } = studio.snapshot();
    const [caret, scene, view, section] = [studio.caret(), studio.scene(), studio.view(), studio.section()];
    const opened = (other: typeof section) => view === "bible" && section === other;
    const at: Position = caret !== null && caret.file === scene ? caret.at : { line: 0, column: 0 };
    return {
      game: manifest.title,
      view: view === "map" ? "story_map" : view,
      section: view === "bible" ? section : null,
      playing: this.#play.player() !== null,
      place: scene === null ? null : studio.project.describePlace(scene, at.line, at.column),
      character: opened("cast") ? studio.person() : null,
      page: opened("notes") ? studio.page() : null,
      unsaved,
      conflicts,
      window: { focused: this.#window.state()?.focused ?? false, minimized: this.#window.state()?.minimized ?? false },
    };
  }

  /** Nobody is taken out of a game they play. */
  #undisturbed(): void {
    if (this.#play.player() !== null) {
      throw new Error("the author is playing the game in Studio's window: the stage is back once they stop, with Shift+F5");
    }
  }

  #jump(place: Place): unknown {
    this.#undisturbed();
    const studio = this.#studio;
    // What the agent wrote a moment ago counts.
    studio.readDisk();
    const { scene, label, line, beat } = place;
    const { file, at } = studio.project.findPlace({ scene, label, line, beat }) as { file: string; at: Position };
    if (!this.#introduced) {
      this.#introduced = true;
      say({ title: t("An agent opened a place in the script"), detail: t("It does so to look at the stage with you.") });
    }
    if (!settings().stage) remember({ stage: true });
    studio.lead(file, at);
    const shown = this.#rehearsal.show(file, at);
    if (!shown) throw new Error("the stage does not show this place: the problems of `scene_validate` say why");
    return studio.project.describePlace(file, at.line, at.column);
  }

  async #capture(show: "stage" | "words" | "window", width = 1280): Promise<unknown> {
    this.#undisturbed();
    const picture = show === "stage" ? await this.#drawn(width) : await this.#seen(show);
    return { ...(picture as object), place: this.#rehearsal.place() };
  }

  /** The stage alone, drawn once more: it is not in the way that the window is minimized or shows something else. */
  async #drawn(width: number): Promise<unknown> {
    const stage = this.#rehearsal.draft()?.snapshot ?? this.#rehearsal.scene();
    if (stage === null) throw new Error("the stage is empty: go to a place with `studio_jump_to` first");
    return this.#studio.project.drawStage(stage as never, width);
  }

  /** Studio's window, or the stage in it. */
  async #seen(show: "words" | "window"): Promise<unknown> {
    const { project } = this.#studio;
    const state = this.#window.state();
    if (state?.minimized) throw new Error("Studio's window is minimized: `show: stage` works without it");
    if (show === "window") return project.capture(null);
    const stage: ViewRef | null = this.#rehearsal.view;
    if (!this.#rehearsal.inView() || stage === null) {
      throw new Error("the stage is not on the screen: go to a place with `studio_jump_to` first");
    }
    const measured = await stage.measure();
    if (measured === null || state === null) throw new Error("the stage is not on the screen");
    const { bounds, pagePosition } = measured;
    return project.capture({
      x: pagePosition.x,
      y: pagePosition.y,
      width: bounds.size.width,
      height: bounds.size.height,
      scale: state.scaleFactor,
    });
  }
}
