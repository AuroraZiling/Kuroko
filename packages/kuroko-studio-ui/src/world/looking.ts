// Who is looked at on their page: with which face, in what, and how they stand.

import { type Accessor, signal } from "nsh";

import { type Dress, usualFace } from "../library/faces";
import type { CharacterCard } from "../native/types";

export interface Looking {
  face: Accessor<string>;
  dress: Accessor<Dress>;
  see(face: string): void;
  wear(outfit: string): void;
  stand(pose: string): void;
}

/** The parts of the page share it: a face that was chosen in one is seen in the others. */
export function looking(character: Accessor<CharacterCard>): Looking {
  const looked = signal(usualFace(character()));
  // The pictures are those of one outfit and one pose at a time.
  const [outfit, pose] = [signal<string | null>(null), signal<string | null>(null)];
  const among = (names: readonly string[] = [], chosen: string | null) => (chosen !== null && names.includes(chosen) ? chosen : names[0]);
  return {
    face: () => (looked() in character().expressions ? looked() : usualFace(character())),
    dress: () => ({ outfit: among(character().outfits, outfit()), pose: among(character().poses, pose()) }),
    see: looked.set,
    wear: outfit.set,
    stand: pose.set,
  };
}
