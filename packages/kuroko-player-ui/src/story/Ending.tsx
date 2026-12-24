import { Text, View } from "nsh";
import { t } from "nsh/i18n";

import { headingFont } from "../fonts";
import type { Player } from "../player";
import { Button, Presence } from "../ui";

/** The last card of a playthrough. */
export function Ending(props: { player: Player }) {
  const { player } = props;
  const ended = () => {
    const beat = player.view()?.beat;
    return beat?.type === "ended" && !player.staging() ? beat : null;
  };
  return (
    <Presence when={ended() !== null} duration={900} class="absolute inset-0 items-center justify-center gap-8 bg-stage/80">
      <Each of={ended() ? [ended()!] : []} key={(beat) => beat}>
        {(beat) => (
          <View class="items-center gap-3">
            <Text class="text-base text-stage-foreground/70">{beat().ending === null ? t("story.end") : t("story.ending")}</Text>
            <If when={beat().title}>
              {(title) => (
                <Text role="header" class="text-center text-5xl leading-tight font-bold text-stage-foreground" style={{ fontFamily: headingFont(player) }}>
                  {title()}
                </Text>
              )}
            </If>
          </View>
        )}
      </Each>
      <Button variant="stage" size="lg" leads onPress={() => player.toTitle()}>
        {t("menu.title")}
      </Button>
    </Presence>
  );
}
