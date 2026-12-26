// What is typed in a field and not kept yet: a field keeps it when the focus goes, and at once when it is asked to.

const drafts = new Set<() => boolean | void>();

/** `commit` keeps what is typed in a field, for as long as the keyboard is in it; `false` where it could not. Returns what ends that. */
export function typing(commit: () => boolean | void): () => void {
  drafts.add(commit);
  return () => drafts.delete(commit);
}

/** Keeps what is typed in the field that has the keyboard, as leaving it would. Whether nothing is left that is only typed. */
export function keepTyped(): boolean {
  return [...drafts].map((commit) => commit() !== false).every(Boolean);
}
