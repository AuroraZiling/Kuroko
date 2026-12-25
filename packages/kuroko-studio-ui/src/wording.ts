// How words are put together in the language of Studio, each with its own marks between them.

import { t } from "./words";

/** A name with what it stands for. */
export const pair = (name: string, value: string): string => t("%{name}: %{value}", { name, value });

/** A few names, one after the other. */
export const listed = (names: readonly string[]): string => names.join(t(", ||between names"));

/** What there is to say about one thing. What does not hold is left out. */
export const phrases = (parts: readonly (string | false | null | undefined)[]): string => parts.filter(Boolean).join(t(", ||between phrases"));
