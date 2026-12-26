import type { Json } from "./native/types";

/** A value of a JSON file that is changed: where it is, what it becomes, and what it was when that began. */
export interface Field {
  path: readonly string[];
  /** `null` takes it out. */
  to: Json;
  from: Json;
}

type Members = { readonly [name: string]: Json | undefined };

const members = (value: Json | undefined): Members | null =>
  value !== null && typeof value === "object" && !Array.isArray(value) ? (value as Members) : null;

/** The value at a path; `null` where there is none. */
export function valueAt(json: Json | undefined, path: readonly string[]): Json {
  let value: Json | undefined = json;
  for (const name of path) value = members(value)?.[name];
  return value ?? null;
}

/** Whether two values are the same, in whatever order their members are. */
export function equal(a: Json | undefined, b: Json | undefined): boolean {
  if ((a ?? null) === (b ?? null)) return true;
  if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((item, at) => equal(item, b[at]));
  const [left, right] = [members(a), members(b)];
  if (left === null || right === null) return false;
  return [...new Set([...Object.keys(left), ...Object.keys(right)])].every((name) => equal(left[name], right[name]));
}

/** What a part of a screen is put to means nothing without how far it is from there: both change together. */
const PLACE = ["anchor", "offset"] as const;

/**
 * The values that differ between two versions of a file, each as small as it can be: what else is in the objects around
 * them is nobody's business. A list is one value.
 */
export function fieldsBetween(before: Json | undefined, after: Json | undefined, path: readonly string[] = []): Field[] {
  if (equal(before, after)) return [];
  // Around a value that is new, or gone, the objects are too. That is no change of its own: something else may be in them by now.
  const around = (value: Json | undefined, other: Json | undefined) => members((value ?? null) === null && Object.keys(members(other) ?? {}).length > 0 ? {} : value);
  const [was, is] = [around(before, after), around(after, before)];
  if (was === null || is === null) return [{ path, from: before ?? null, to: after ?? null }];
  const placed = path.length === 2 && path[0] === "layout" && PLACE.some((name) => !equal(was[name], is[name]));
  const names = [...new Set([...Object.keys(was), ...Object.keys(is)])];
  const rest = names.filter((name) => !placed || !(PLACE as readonly string[]).includes(name));
  return [
    ...(placed ? PLACE.map((name) => ({ path: [...path, name], from: was[name] ?? null, to: is[name] ?? null })) : []),
    ...rest.flatMap((name) => fieldsBetween(was[name], is[name], [...path, name])),
  ];
}

/** The same fields, but where they take the last value out of an object, it goes too. */
export function pruned(now: Json, fields: readonly Field[]): Field[] {
  const under = (path: readonly string[], field: Field) => path.every((name, at) => field.path[at] === name);
  let all = [...fields];
  for (const { path, to } of fields) {
    if (to !== null) continue;
    for (let around = path.slice(0, -1); around.length > 0; around = around.slice(0, -1)) {
      const object = members(valueAt(now, around));
      const stays = (name: string) => !all.some((field) => field.to === null && field.path.length === around.length + 1 && under([...around, name], field));
      if (object === null || Object.keys(object).some(stays) || all.some((field) => field.to !== null && under(around, field))) break;
      all = [...all.filter((field) => !under(around, field)), { path: around, to: null, from: object as Json }];
    }
  }
  return all;
}

/** The fields that somebody else has changed as well, to something else than they are to become. */
export const clashing = (now: Json, fields: readonly Field[]): Field[] =>
  fields.filter(({ path, from, to }) => ![from, to].some((known) => equal(valueAt(now, path), known)));
