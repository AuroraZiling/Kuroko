import { type JSX, Scroll, Text, View, windowSize } from "nsh";
import { Dialog as Base } from "nsh/base";

import { t } from "../words";
import { Button } from "./Button";

export interface DialogProps {
  open: boolean;
  title: string;
  /** What it is about, under the title. */
  message?: string;
  /** What the button that does it says; the owner closes the dialog. */
  action: string;
  /** What the other one says, where nothing is called off. */
  cancel?: string;
  danger?: boolean;
  /** It has more in it than a question. */
  wide?: boolean;
  disabled?: boolean;
  onConfirm: () => void;
  onClose: () => void;
  children?: JSX.Element;
}

/** What a dialog has around its form: its title, its buttons, and some of the window. What is higher than the rest is scrolled. */
const AROUND = 220;
const LEAST = 160;

/** A question, or a short form. */
export function Dialog(props: DialogProps) {
  return (
    <Base
      open={props.open}
      role={props.children === undefined ? "alertdialog" : "dialog"}
      animation="fade"
      accessibilityLabel={props.title}
      accessibilityDescription={props.message}
      onOpenChange={({ open }) => !open && props.onClose()}
      backdropClass="bg-veil"
      class="flex-1 items-center justify-center"
      style={{ pointerEvents: "box-none" }}
    >
      <View class={`${props.wide ? "w-145" : "w-115"} gap-5 rounded-(--radius-popup) border border-border bg-popover p-6 shadow-xl`}>
        <View class="gap-1.5">
          <Text role="header" class="text-lead font-semibold text-popover-foreground">{props.title}</Text>
          <If when={props.message}>
            {(message) => <Text class="text-body text-muted-foreground">{message()}</Text>}
          </If>
        </View>
        <If when={props.children !== undefined}>
          {/* The room around it is for the rings of what has the focus. */}
          <Scroll class="-mx-1.5 -my-1.5" style={{ maxHeight: Math.max(LEAST, windowSize().height - AROUND) }}>
            <View class="px-1.5 py-1.5">{props.children}</View>
          </Scroll>
        </If>
        <View class="flex-row justify-end gap-2">
          <Button variant="ghost" onPress={props.onClose}>{props.cancel ?? t("Cancel")}</Button>
          <Button
            variant={props.danger ? "danger" : "primary"}
            disabled={props.disabled}
            onPress={props.onConfirm}
          >
            {props.action}
          </Button>
        </View>
      </View>
    </Base>
  );
}
