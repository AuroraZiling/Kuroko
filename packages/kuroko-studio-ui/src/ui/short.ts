import { signal } from "nsh";

export interface Short {
  /** Whether some of it may be left out for want of room. */
  short: () => boolean;
  /** For the `Text` that shows it, which takes all the room there is. */
  onLayout: (event: { bounds: { size: { width: number } } }) => void;
  onTextLayout: (event: { lines: { bounds: { size: { width: number } } }[] }) => void;
}

/** How wide the widest letter is: a line that is cut short leaves less than that. */
const LETTER = 16;

/**
 * Tells whether a line may be cut short, for whoever then shows all of it elsewhere. A cut line still reports all of its
 * words, but it fills its room up to the next letter. One that only just fits does that too.
 */
export function shortened(): Short {
  const room = signal<number | null>(null);
  const line = signal(0);
  return {
    short: () => room() !== null && line() > 0 && room()! - line() < LETTER,
    onLayout: ({ bounds }) => room.set(bounds.size.width),
    onTextLayout: ({ lines }) => line.set(lines[0]?.bounds.size.width ?? 0),
  };
}
