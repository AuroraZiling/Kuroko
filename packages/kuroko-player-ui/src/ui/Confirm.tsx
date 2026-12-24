import { signal, Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { t } from "nsh/i18n";

import { Button } from "./Button";
import { Field } from "./Field";
import { FrameContext } from "./frame";
import { Layer } from "./Layer";
import { Settle } from "./Settle";

export interface ConfirmProps {
  open: boolean;
  title: string;
  message: string;
  /** What the button that does it says. */
  action: string;
  danger?: boolean;
  /** Has something written, too: what it is, what is there already, and the most characters it takes. */
  field?: { label: string; value: string; most: number };
  /** Its button was pressed, with this in the field; the owner closes the dialog. */
  onConfirm: (text: string) => void;
  onClose: () => void;
}

/** Asks before something that cannot be taken back, or for a few words. */
export function Confirm(props: ConfirmProps) {
  const frame = FrameContext();
  const text = signal("");
  const field = (given: NonNullable<ConfirmProps["field"]>) => {
    text.set(given.value);
    return (
      <Field label={given.label} value={text()} most={given.most} autoFocus onChange={text.set} onSubmit={() => props.onConfirm(text())} />
    );
  };
  return (
    <Dialog
      open={props.open}
      role={props.field ? "dialog" : "alertdialog"}
      animation="fade"
      accessibilityLabel={props.title}
      accessibilityDescription={props.message}
      onOpenChange={({ open }) => !open && props.onClose()}
      backdropClass="bg-scrim"
      class="flex-1 items-center justify-center"
      style={{ pointerEvents: "box-none" }}
    >
      <Layer open={() => props.open} close={props.onClose}>
        <Settle from={0.96}>
          <View
            class="w-110 gap-6 rounded-(--radius-lg) border border-border bg-card p-6 shadow-xl"
            style={{ transform: [{ scale: frame().scale }] }}
          >
            <View class="gap-2">
              <Text class="text-xl font-semibold text-card-foreground">{props.title}</Text>
              <Text class="text-base leading-6 text-muted-foreground">{props.message}</Text>
            </View>
            <If when={props.field}>{(given) => field(given())}</If>
            <View class="flex-row justify-end gap-3">
              <Button variant="ghost" onPress={props.onClose}>{t("ask.cancel")}</Button>
              <Button
                variant={props.danger ? "danger" : "primary"}
                onPress={() => props.onConfirm(text())}
              >
                {props.action}
              </Button>
            </View>
          </View>
        </Settle>
      </Layer>
    </Dialog>
  );
}
