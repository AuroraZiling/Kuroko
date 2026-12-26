import { type JSX, signal } from "nsh";

import type { VariableType } from "../native/types";
import type { Studio } from "../studio";
import { Dialog, Field, TextInput } from "../ui";
import { t, told } from "../words";
import { NAME, readValue, show, TYPES, ValueInput, variablesOf } from "../world/VariableForm";

export interface NewVariableProps {
  studio: Studio;
  /** What it has to hold. */
  type: VariableType;
  name: string;
  onClose: () => void;
  /** What the script says with it. Both are one change to take back. */
  write: (name: string) => void;
}

/** A variable for what a screen answers, made where the answer is kept. */
export function NewVariable(props: NewVariableProps): JSX.Element {
  const { studio, type } = props;
  const known = TYPES.find(({ value }) => value === type)!;
  const name = signal(props.name);
  const text = signal(show(known.first));
  const problem = () => {
    const now = name().trim();
    if (now === "") return null;
    if (!NAME.test(now)) return t("Letters, digits and _ only, with dots between parts.");
    return variablesOf(studio.snapshot()).some(({ path }) => path === now) ? t("There is one of this name already.") : null;
  };
  const make = () => {
    const [called, first] = [name().trim(), readValue(type, text())!];
    const done = studio.together(t("The variable was not made"), (project) => project.declareVariable(called, type, first), () => props.write(called));
    if (done) props.onClose();
  };
  return (
    <Dialog
      open
      title={t("New variable")}
      message={t("The answer is kept in it. It holds this: %{type}.", { type: told([known])[0]!.title.toLowerCase() })}
      action={t("Create")}
      disabled={name().trim() === "" || problem() !== null || readValue(type, text()) === undefined}
      onClose={props.onClose}
      onConfirm={make}
    >
      <Field layout="row" label={t("Name")} problem={problem()}>
        <TextInput label={t("Name")} autoFocus mono value={name()} onInput={name.set} />
      </Field>
      <Field layout="row" label={t("Starts as")}>
        <ValueInput label={t("Starts as")} type={type} text={text()} onInput={text.set} />
      </Field>
    </Dialog>
  );
}
