// How words are put together in the language of Studio, each with its own marks between them.

import { t } from "./words";

/** A name with what it stands for. */
export const pair = (name: string, value: string): string => t("%{name}: %{value}", { name, value });

/** A few names, one after the other. */
export const listed = (names: readonly string[]): string => names.join(t(", ||between names"));

/** A day and a time by the clock of the computer, in the order that every language reads. */
export function moment(time: number): string {
  const at = new Date(time);
  const two = (number: number) => String(number).padStart(2, "0");
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())} ${two(at.getHours())}:${two(at.getMinutes())}`;
}

/** What there is to say about one thing. What does not hold is left out. */
export const phrases = (parts: readonly (string | false | null | undefined)[]): string => parts.filter(Boolean).join(t(", ||between phrases"));
