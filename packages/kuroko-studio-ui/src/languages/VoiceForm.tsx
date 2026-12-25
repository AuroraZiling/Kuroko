import { type JSX, Text, View } from "nsh";

import { pickAsset } from "../files";
import { spaced } from "../library/items";
import type { VoiceLine } from "../native/types";
import type { Studio } from "../studio";
import { Button } from "../ui";
import { t } from "../words";
import type { Recordings } from "./reviewing";
import { takeVoices } from "./takes";

/** The line that is open in full, and its recording: to be heard, and to be put in place of it. */
export function VoiceForm(props: { studio: Studio; queue: Recordings }): JSX.Element {
  const { studio, queue } = props;
  return (
    <If when={queue.line()} else={<Text class="text-body text-pretty text-muted-foreground">{t("Choose a line in the list to hear it, or to give it its recording.")}</Text>}>
      {(line) => <Line studio={studio} line={line()} language={queue.language()} />}
    </If>
  );
}

function Line(props: { studio: Studio; line: VoiceLine; language: string | null }): JSX.Element {
  const { studio } = props;
  const { listener } = studio;
  const choose = async () => {
    // Another line may be open by the time the file is chosen.
    const [language, { key }] = [props.language, props.line];
    const from = await pickAsset("voice");
    if (from !== null) takeVoices(studio, language, [from], key);
  };
  const heard = () => props.line.clip !== undefined && listener.heard() === props.line.clip;
  const about = () => [props.line.key, `${props.line.file}:${props.line.line}`].filter(Boolean).join(" · ");
  return (
    <View role="group" accessibilityLabel={t("The line")} class="gap-3">
      <View class="min-h-7 flex-row items-center gap-2.5">
        <Text class="shrink-0 text-body font-semibold text-foreground">{props.line.name ?? t("Narrator")}</Text>
        <If when={props.line.expression}>{(face) => <Text class="shrink-0 text-note text-muted-foreground">{spaced(face())}</Text>}</If>
        <View class="min-w-0 flex-1">
          <Text class="truncate text-note text-faint">{about()}</Text>
        </View>
        <Button size="sm" variant="ghost" icon="scene" hint={t("Opens the script at this line")} onPress={() => studio.go(props.line.file, { line: props.line.line - 1, column: 0 })}>
          {t("Edit in Write")}
        </Button>
      </View>
      <If when={props.line.before}>
        {(before) => <Text class="text-note text-pretty text-faint">{before()}</Text>}
      </If>
      <Text class="text-lead text-pretty text-foreground">{props.line.text}</Text>
      <View class="flex-row flex-wrap items-center gap-2">
        <If when={props.line.clip}>
          {(clip) => (
            <Button size="sm" icon={heard() ? "stop" : "play"} onPress={() => listener.toggle(clip())}>{heard() ? t("Stop it") : t("Listen to it")}</Button>
          )}
        </If>
        <Button size="sm" icon="mic" disabled={props.line.key === null} onPress={() => void choose()}>
          {props.line.clip === undefined ? t("Choose its recording…") : t("Another recording…")}
        </Button>
      </View>
      <Text class="text-note text-pretty text-muted-foreground">
        {props.line.clip ?? (props.line.key === null ? t("It has no id yet.") : t("Its recording will be %{file}", { file: `assets/audio/voice/${props.line.key}` }))}
      </Text>
    </View>
  );
}
