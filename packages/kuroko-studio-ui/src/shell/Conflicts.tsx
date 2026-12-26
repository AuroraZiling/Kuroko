import { type JSX, Text, View } from "nsh";

import type { Studio } from "../studio";
import { Button, Dialog, Icon } from "../ui";
import { t } from "../words";

/** Asks whose value it is to be, where somebody else changed the one the writer was at. */
export function Asked(props: { studio: Studio }): JSX.Element {
  const { question } = props.studio;
  return (
    <Dialog
      open={question() !== null}
      title={question()?.title ?? ""}
      message={question()?.message}
      cancel={question()?.cancel ?? t("Take theirs")}
      action={question()?.action ?? t("Keep mine")}
      onClose={() => question.set(null)}
      onConfirm={() => {
        const asked = question();
        question.set(null);
        asked?.mine();
      }}
    />
  );
}

/** What needs a decision before the files are right again. */
export function Conflicts(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  return (
    <View accessibilityLiveRegion="polite">
      <If when={studio.snapshot().broken}>
        {(why) => (
          <View class="flex-row items-center gap-2.5 border-b border-border bg-destructive/10 px-4 py-2">
            <Icon name="error" class="tint-destructive" />
            <Text class="flex-1 text-body text-foreground">
              {t("The files do not make a game right now: %{why}. Studio shows the last ones that did.", { why: why() })}
            </Text>
          </View>
        )}
      </If>
      <Each of={studio.snapshot().conflicts} key={(file) => file}>
        {(file) => (
          <View class="flex-row items-center gap-2.5 border-b border-border bg-warning/12 px-4 py-2">
            <Icon name="warning" class="tint-warning" />
            <Text class="flex-1 text-body text-foreground">
              {t("Another program changed %{file} while you did. The version you do not keep stays in .cache/recovered.", { file: file() })}
            </Text>
            <Button size="sm" onPress={() => studio.resolve(file(), false)}>{t("Take theirs")}</Button>
            <Button size="sm" variant="primary" onPress={() => studio.resolve(file(), true)}>{t("Keep mine")}</Button>
          </View>
        )}
      </Each>
    </View>
  );
}
