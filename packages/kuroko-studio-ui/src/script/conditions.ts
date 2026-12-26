// Conditions in plain words, and the variables they are about.

import { StudioScript } from "kuroko/studio";

import type { Condition, Snapshot, Test, VariableType } from "../native/types";
import { t, w } from "../words";

/** A condition as its comparisons; `null` for one that is more than that. */
export const readCondition = (source: string): Condition | null =>
  StudioScript.condition(source) as unknown as Condition | null;

/** Those comparisons as the script writes them. Throws when one of them is none. */
export const writeCondition = (condition: Condition): string => StudioScript.writeCondition(condition as never);

/** What is wrong with an expression, if anything. */
export const expressionProblem = (source: string): string | null => StudioScript.expressionProblem(source) ?? null;

/** What a variable holds, or `null` for one that nobody declared. */
export function typeOf(snapshot: Snapshot, variable: string): VariableType | null {
  const { variables, persistent_variables: kept } = snapshot.manifest;
  const declared = variable.startsWith("persistent.") ? kept[variable.slice(11)] : variables[variable];
  return declared?.type ?? null;
}

/** The comparisons in words. */
export const COMPARED: { [op in Test["op"]]: string } = {
  "==": w("is"),
  "!=": w("is not"),
  ">": w("is more than"),
  ">=": w("is at least"),
  "<": w("is less than"),
  "<=": w("is at most"),
};

const OTHERWISE: { [op in Test["op"]]: Test["op"] } = { "==": "!=", "!=": "==", ">": "<=", ">=": "<", "<": ">=", "<=": ">" };

/** The condition that is true whenever `condition` is not. */
const opposite = ({ any, tests }: Condition): Condition => ({
  any: !any,
  tests: tests.map(({ variable, op, value }) =>
    op === "==" && (value === "true" || value === "false")
      ? { variable, op, value: value === "true" ? "false" : "true" }
      : { variable, op: OTHERWISE[op], value },
  ),
});

/** What a way of the story asks for, in words: `if affection.rin is at least 2`. */
export function whenWords(condition: string): string {
  if (condition === "else") return t("if nothing before it is true");
  // What locks an option is what must not be.
  const locked = /^!\((.*)\)$/s.exec(condition)?.[1];
  const read = locked === undefined ? null : readCondition(locked);
  return t("if %{condition}", { condition: read === null ? conditionWords(condition) : say(opposite(read)) });
}

/** A condition in words: `affection.rin is at least 2, and read_letter is yes`. */
export function conditionWords(source: string): string {
  const condition = readCondition(source);
  return condition === null ? source : say(condition);
}

function say(condition: Condition): string {
  const said = (value: string) => (value === "true" ? t("yes") : value === "false" ? t("no") : value);
  const words = condition.tests.map(({ variable, op, value }) =>
    t("%{variable} %{compared} %{value}", { variable, compared: t(COMPARED[op]), value: said(value) }),
  );
  return words.join(condition.any ? t(", or ") : t(", and "));
}

/** The condition that a line of a script asks for; `null` for a line that asks for none. */
export const conditionIn = (line: string): string | null => (/^\s*@(?:if|elif)\s+(.+)$/.exec(line) ?? /\[if:\s*([^\]]+)\]/.exec(line))?.[1]?.trim() ?? null;

/** What a new comparison is about: the first variable there is. */
export function firstTest(snapshot: Snapshot): Test | null {
  const { variables, persistent_variables: kept } = snapshot.manifest;
  const paths = [...Object.keys(variables), ...Object.keys(kept).map((name) => `persistent.${name}`)];
  return paths.length === 0 ? null : testOf(snapshot, paths[0]!);
}

/** A comparison that fits what a variable holds. */
export function testOf(snapshot: Snapshot, variable: string): Test {
  switch (typeOf(snapshot, variable)) {
    case "int":
    case "float":
      return { variable, op: ">=", value: "1" };
    case "string":
      return { variable, op: "==", value: '""' };
    default:
      return { variable, op: "==", value: "true" };
  }
}

/** The text of a string literal; `null` when it is something else. */
export function unquoted(value: string): string | null {
  if (!/^".*"$/s.test(value)) return null;
  try {
    return JSON.parse(value) as string;
  } catch {
    return null;
  }
}

/** A number as the script writes it; `null` when it is something else. */
export const numberOf = (value: string): number | null => (/^-?\d+(\.\d+)?$/.test(value.trim()) ? Number(value) : null);
