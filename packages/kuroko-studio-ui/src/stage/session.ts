import type { StudioProject } from "kuroko/studio";
import type { Session } from "kuroko-player-ui";

/** A beat of the story: `BeatAnchor` of `kuroko-project`. */
export interface Anchor {
  scene: string;
  label: string;
  ordinal: number;
  /** A fingerprint of its words. */
  text_hash: string;
  /** Its own id, where the script gives it one. */
  beat_id?: string;
}

export type Native = ReturnType<StudioProject["rehearse"]>;

/** What a player has as its session: the game as it is being edited, with `instead` in the place of what it has too. */
export function sessionOf(project: StudioProject, native: Native, instead: { [method: string]: unknown } = {}): Session {
  const own: { [method: string]: unknown } = {
    // The edits are the project's, not on disk.
    remote: (command: { op: string }) => (command.op === "reload" ? project.refresh(native) : native.remote(command)),
    ...instead,
  };
  return new Proxy(native, {
    get(target, name) {
      if (name in own) return own[name as string];
      const value: unknown = Reflect.get(target, name, target);
      return typeof value === "function" ? value.bind(target) : value;
    },
  }) as unknown as Session;
}
