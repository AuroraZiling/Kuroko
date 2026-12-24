import { type Accessor, cleanup, Overlay, signal, Text, View } from "nsh";
import { Toast, type ToastEntry, ToastManager, ToastStack } from "nsh/base";

import { t } from "../words";
import { Button, IconButton } from "./Button";
import { Icon } from "./Icon";

/** Something Studio says once. */
export interface Notice {
  /** Without one it only tells. */
  kind?: "done" | "problem";
  title: string;
  /** For something that goes on, what it is at. */
  detail?: string | Accessor<string>;
  /** It stays until it is taken away: what it says is still so. */
  lasting?: boolean;
  action?: { label: string; run: () => void };
}

const SIGNS = {
  done: { icon: "check", class: "tint-success" },
  problem: { icon: "error", class: "tint-destructive" },
  note: { icon: "info", class: "tint-muted-foreground" },
} as const;

const TICK_MS = 50;
/** A notice goes soon, and a problem once it is read. One that offers something stays. */
const DONE_MS = 5000;
const PROBLEM_MS = 12000;

const manager = new ToastManager();
const shown = signal<ToastEntry[]>([]);
const notices = new Map<string, Notice>();
const sync = () => shown.set(manager.visible(3));
let count = 0;

const dismiss = (id: string) => {
  manager.dismiss(id);
  sync();
};

/** Says something in the corner of the window. What it gives back takes it away again. */
export function say(notice: Notice): () => void {
  count += 1;
  const id = `notice-${count}`;
  notices.set(id, notice);
  const timeout = notice.action || notice.lasting ? null : notice.kind === "problem" ? PROBLEM_MS : DONE_MS;
  manager.push(id, { title: notice.title }, { timeout });
  sync();
  return () => dismiss(id);
}

/** What went wrong, in the corner of the window. */
export function complain(title: string, error: unknown): void {
  const detail = error instanceof Error ? error.message : String(error);
  say({ kind: "problem", title, detail });
}

/** Where notices show. */
export function Toaster() {
  const held = signal(false);
  const timer = setInterval(() => {
    if (shown().length > 0 && manager.advance(held()).changed) sync();
  }, TICK_MS);
  cleanup(() => clearInterval(timer));
  return (
    <Overlay class="right-4 bottom-4 w-88" style={{ pointerEvents: "box-none" }}>
      <ToastStack placement="bottomRight" class="w-88" onExpandedChange={({ expanded }) => held.set(expanded)}>
        <Each of={shown()} key={(entry) => entry.id}>
          {(entry) => {
            const notice = notices.get(entry().id)!;
            const sign = SIGNS[notice.kind ?? "note"];
            const detail = () => (typeof notice.detail === "function" ? notice.detail() : notice.detail);
            return (
              <Toast
                transitionStatus={entry().status}
                role={notice.kind === "problem" ? "alert" : "status"}
                accessibilityLabel={[notice.title, detail()].filter(Boolean).join(". ")}
                onDismissRequest={() => dismiss(entry().id)}
                class="flex-row items-start gap-2.5 rounded-(--radius-popup) border border-border bg-popover p-3 shadow-lg transition duration-180 ease-out motion-reduce:duration-0"
                startingClass="opacity-0 translate-y-3"
                endingClass="opacity-0"
              >
                <View class="pt-0.5">
                  <Icon name={sign.icon} class={sign.class} />
                </View>
                <View class="flex-1 gap-0.5">
                  <Text class="text-body font-medium text-popover-foreground">{notice.title}</Text>
                  <If when={detail()}>
                    {(words) => <Text class="line-clamp-6 text-note text-popover-foreground/75">{words()}</Text>}
                  </If>
                  <If when={notice.action}>
                    {(action) => (
                      <Button
                        size="sm"
                        class="mt-1.5 self-start"
                        onPress={() => {
                          dismiss(entry().id);
                          action().run();
                        }}
                      >
                        {action().label}
                      </Button>
                    )}
                  </If>
                </View>
                <IconButton icon="close" size="sm" label={t("Dismiss")} onPress={() => dismiss(entry().id)} />
              </Toast>
            );
          }}
        </Each>
      </ToastStack>
    </Overlay>
  );
}
