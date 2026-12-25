import { type JSX, View } from "nsh";

import { Field, IconButton } from "../ui";
import { t } from "../words";

export interface OwnProps {
  label: string;
  hint?: string;
  /** What the button that lets go of it says. */
  undo: string;
  /** The game has this otherwise than it would be. */
  own: boolean;
  onReset: () => void;
  children: JSX.Element;
}

/** A value the game can have of its own. Then a dot is at its name, and a button lets go of it. */
export function Own(props: OwnProps): JSX.Element {
  return (
    <Field layout="row" label={props.label} hint={props.hint} own={props.own ? t("This game's own") : null}>
      <View class="flex-row items-center gap-1">
        <View class="min-w-0 flex-1">{props.children}</View>
        {/* Its place stays free: the controls keep their width. */}
        <View class={`self-start pt-0.5 ${props.own ? "" : "invisible"}`}>
          <IconButton size="sm" icon="restart" label={props.undo} disabled={!props.own} onPress={props.onReset} />
        </View>
      </View>
    </Field>
  );
}
