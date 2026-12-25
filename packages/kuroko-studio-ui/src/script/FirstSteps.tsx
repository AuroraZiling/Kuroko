import { effect, type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { pickAsset } from "../files";
import { PICTURES } from "../library/items";
import { remember, settings } from "../settings";
import type { Rehearsal } from "../stage/rehearsal";
import type { Studio } from "../studio";
import { Icon, IconButton, PRESSABLE } from "../ui";
import { t } from "../words";

/** The line an empty game begins with: what is written takes its place. */
const BEGINNING = "Something happens here.";

interface Step {
  title: string;
  hint: string;
  done: boolean;
  run: () => void;
}

/**
 * What to do first in an empty game: write, show, play. It stands over the page of the game that was made last until
 * all of it was done or it was sent away, and holds nothing up.
 */
export function FirstSteps(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const kept = () => {
    const { first } = settings();
    return first !== null && first.folder === studio.snapshot().folder ? first : null;
  };
  /** The line of the open scene that the game began with. */
  const beginning = () => {
    studio.revision();
    const file = studio.scene();
    const lines = (file === null ? "" : (studio.buffer(file)?.text() ?? "")).split("\n");
    const line = lines.findIndex((line) => line.trim() === BEGINNING);
    return file === null || line === -1 ? null : { file, at: { line, column: lines[line]!.length } };
  };
  const written = () => beginning() === null || (studio.sceneInfo()?.beats ?? 0) > 1;
  const bring = async () => {
    const file = await pickAsset("bg");
    const placed = file && studio.importAsset("bg", null, file);
    const key = placed && studio.snapshot().assets.find((asset) => asset.file === placed)?.key;
    if (key) rehearsal.backdrop("bg", key);
  };
  const steps = (): Step[] => [
    {
      title: t("Write a line"),
      hint: t("In place of the one that is there. Enter begins the next one"),
      done: written(),
      run: () => {
        const to = beginning() ?? studio.caret();
        if (to !== null) studio.go(to.file, to.at);
      },
    },
    {
      title: t("Add a picture"),
      hint: t("One from this computer, behind the line on the stage"),
      done: studio.snapshot().assets.some(({ kind }) => kind !== null && (PICTURES as readonly string[]).includes(kind)),
      run: () => void bring(),
    },
    {
      title: t("Play from here||the game"),
      hint: t("The game, from the line at the caret"),
      done: kept()?.played ?? false,
      run: () => {
        remember({ first: { folder: studio.snapshot().folder, played: true } });
        studio.shortcuts["shift+f5"]?.();
      },
    },
  ];
  /** The one that is next. */
  const next = () => steps().findIndex(({ done }) => !done);
  // Once all is done they are gone for good, whatever is taken out again.
  effect(() => {
    if (kept() !== null && next() === -1) queueMicrotask(() => remember({ first: null }));
  });
  return (
    <If when={kept() !== null && next() !== -1}>
      <View
        role="group"
        accessibilityLabel={t("First steps")}
        class="@container mx-3 mb-2 h-11 flex-row items-center gap-0.5 rounded-(--radius-card) border border-border bg-card px-1"
      >
        <Each of={steps()} key={(_, index) => index}>
          {(step, index) => (
            <>
              <If when={index() > 0}>
                <Icon name="chevronRight" size="xs" class="tint-faint" />
              </If>
              <Base
                accessibilityLabel={step().done ? t("%{step}, done", { step: step().title }) : step().title}
                accessibilityHint={step().hint}
                onPress={() => step().run()}
                class={`h-9 flex-row items-center gap-2 rounded-(--radius-control) px-2 hover:bg-hover active:bg-press ${PRESSABLE}`}
              >
                <View
                  class={`size-5 items-center justify-center rounded-full transition-colors duration-120 ${
                    step().done ? "" : index() === next() ? "bg-accent" : "border border-input"
                  }`}
                >
                  <If
                    when={step().done}
                    else={
                      <Text class={`text-note font-semibold tabular-nums ${index() === next() ? "text-accent-foreground" : "text-muted-foreground"}`}>
                        {index() + 1}
                      </Text>
                    }
                  >
                    <Icon name="check" size="sm" class="tint-success" />
                  </If>
                </View>
                {/* A narrow page names only what is next. */}
                <Text
                  class={`text-body ${index() === next() ? "font-medium text-foreground" : "hidden text-muted-foreground @min-[470px]:flex"}`}
                >
                  {step().title}
                </Text>
              </Base>
            </>
          )}
        </Each>
        <View class="flex-1" />
        <IconButton icon="close" size="sm" label={t("Dismiss the first steps")} onPress={() => remember({ first: null })} />
      </View>
    </If>
  );
}
