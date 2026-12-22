import { cleanup, signal, Text, View } from "nsh";
import { Toast, type ToastEntry, ToastManager, ToastStack } from "nsh/base";

import { follow } from "../follow";

const SHOWN_MS = 2600;
const TICK_MS = 50;

/** Shows short messages at the top, one after another. */
export function Toaster(props: { message: { id: number; text: string } | null }) {
  const manager = new ToastManager();
  const entries = signal<readonly ToastEntry[]>([]);
  const held = signal(false);
  let timer: number | undefined;
  const stop = () => {
    clearInterval(timer);
    timer = undefined;
  };
  const sync = () => entries.set(manager.visible(2));
  // Time passes only while there is something to show.
  const tick = () => {
    if (manager.advance(held()).changed) sync();
    if (manager.isEmpty()) stop();
  };
  follow(
    () => props.message,
    (message) => {
      if (message === null) return;
      manager.push(String(message.id), message.text, { timeout: SHOWN_MS });
      sync();
      timer ??= setInterval(tick, TICK_MS);
    },
  );
  cleanup(stop);
  return (
    <View class="absolute inset-x-0 top-6 items-center" style={{ pointerEvents: "box-none" }}>
      <ToastStack placement="topCenter" class="w-100" closeOnEscape={false} onExpandedChange={(e) => held.set(e.expanded)}>
        <Each of={entries()} key={(toast) => toast.id}>
          {(toast) => (
            <Toast
              transitionStatus={toast().status}
              accessibilityLabel={String(toast().value)}
              role="status"
              swipeDirection="up"
              onDismissRequest={() => {
                manager.dismiss(toast().id);
                sync();
              }}
              class="self-center rounded-(--radius) border border-border bg-card px-5 py-3 shadow-lg transition-all duration-200"
              startingClass="opacity-0 -translate-y-4"
              endingClass="opacity-0 -translate-y-2"
            >
              <Text class="text-center text-base text-card-foreground">{String(toast().value)}</Text>
            </Toast>
          )}
        </Each>
      </ToastStack>
    </View>
  );
}
