import type { JSX } from "nsh";

import type { VariableType } from "../native/types";
import { type Option, Suggest } from "../ui";
import { ValueInput } from "../world/VariableForm";

export interface AnswerInputProps {
  label: string;
  type: VariableType;
  /** What it can well be. */
  options: readonly Option[];
  /** The value as text. */
  text: string;
  onInput: (text: string) => void;
}

/** One of the things that a call can answer: from what is known, or anything else of its type. */
export function AnswerInput(props: AnswerInputProps): JSX.Element {
  /** Who types the name of something means it. */
  const take = (words: string) => props.onInput(props.options.find(({ title }) => title === words)?.value ?? words);
  return (
    <If when={props.type === "string"} else={<ValueInput label={props.label} type={props.type} text={props.text} onInput={props.onInput} />}>
      <Suggest label={props.label} options={props.options} value={props.text} onType={take} onChange={props.onInput} />
    </If>
  );
}
