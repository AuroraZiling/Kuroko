import { Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { t } from "nsh/i18n";

import { Button } from "./Button";
import { FrameContext } from "./frame";
import { Settle } from "./Settle";

export interface ConfirmProps {
  open: boolean;
  title: string;
  message: string;
  /** What the button that does it says. */
  action: string;
  danger?: boolean;
  /** Its button was pressed; the owner closes the dialog. */
  onConfirm: () => void;
  onClose: () => void;
}

/** Asks before something that cannot be taken back. */
export function Confirm(props: ConfirmProps) {
  const frame = FrameContext();
  return (
    <Dialog
      open={props.open}
      role="alertdialog"
      animation="fade"
      accessibilityLabel={props.title}
      accessibilityDescription={props.message}
      onOpenChange={({ open }) => !open && props.onClose()}
      backdropClass="bg-scrim"
      class="flex-1 items-center justify-center"
      style={{ pointerEvents: "box-none" }}
    >
      <Settle from={0.96}>
        <View
          class="w-110 gap-6 rounded-(--radius-lg) border border-border bg-card p-6 shadow-xl"
          style={{ transform: [{ scale: frame().scale }] }}
        >
          <View class="gap-2">
            <Text class="text-xl font-semibold text-card-foreground">{props.title}</Text>
            <Text class="text-base leading-6 text-muted-foreground">{props.message}</Text>
          </View>
          <View class="flex-row justify-end gap-3">
            <Button variant="ghost" onPress={props.onClose}>{t("ask.cancel")}</Button>
            <Button
              variant={props.danger ? "danger" : "primary"}
              onPress={props.onConfirm}
            >
              {props.action}
            </Button>
          </View>
        </View>
      </Settle>
    </Dialog>
  );
}
