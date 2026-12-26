import { type JSX, Text, View } from "nsh";

import type { GameLanguage } from "../native/types";
import type { Studio, Tongue } from "../studio";
import { Button, ButtonFace, type Commands, Icon, IconButton, Menu, MoreButton, RING, Tabs } from "../ui";
import { t } from "../words";
import { AddLanguage } from "./AddLanguage";
import { Exchange } from "./Exchange";
import type { Reviewing } from "./reviewing";
import { pickVoices, writeVoices } from "./takes";
import { done, languagesOf, share } from "./tongues";

/** From how many points on there is room for the way back in words. */
const NAMED = 420;

/** Where the writer is among the languages, with the way back to all of them and across to another. */
export function Crumbs(props: { studio: Studio; reviewing: Reviewing; language: GameLanguage | null; width: number }): JSX.Element {
  const { studio, reviewing } = props;
  const { tongue } = studio;
  const back = () => studio.openTongue({ part: "numbers", tag: "" });
  const part = () => (props.language === null ? "numbers" : tongue().part);
  return (
    <View role="toolbar" accessibilityLabel={t("Languages")} class="h-12 flex-row items-center gap-1 px-3">
      <If
        when={part() !== "numbers" ? props.language : null}
        else={
          <>
            <Text role="header" class="flex-1 truncate px-1 text-body font-semibold text-foreground">{t("Languages")}</Text>
            <AddLanguage studio={studio} />
          </>
        }
      >
        {(language) => (
          <>
            {/* The name of the language needs the room more than the way back does. */}
            <If when={props.width < NAMED} else={<Button size="sm" variant="ghost" class="-ml-1.5" hint={t("How much there is, and every language")} onPress={back}>{t("Languages")}</Button>}>
              <IconButton size="sm" icon="previous" label={t("Languages")} onPress={back} />
            </If>
            <If when={props.width >= NAMED}>
              <Icon name="chevronRight" size="xs" class="tint-faint" />
            </If>
            <Switcher studio={studio} language={language()} />
            <View class="min-w-1 flex-1" />
            {/* The scripts are written in one of them: it has only its voices. */}
            <If when={!language().own}>
              <Tabs
                size="sm"
                label={t("What of it")}
                value={part() as "texts" | "voices"}
                onChange={(part) => studio.openTongue({ part, tag: language().tag })}
                items={[
                  { value: "texts", label: t("Texts") },
                  { value: "voices", label: t("Voices") },
                ]}
              />
            </If>
            <If when={!language().damaged}>
              <If
                when={part() === "texts"}
                else={
                  <MoreButton
                    label={t("What to do with these recordings")}
                    commands={[
                      {
                        label: t("Write what to read…"),
                        about: t("A table and a page to read from, for each voice"),
                        icon: "export",
                        run: () => void writeVoices(studio, reviewing.voices.language(), reviewing.voices.missing()),
                      },
                      {
                        label: t("Take recordings in…"),
                        about: t("A folder with files that are called after the ids of their lines"),
                        icon: "mic",
                        run: () => void pickVoices(studio, reviewing.voices.language()),
                      },
                    ]}
                  />
                }
              >
                <Exchange studio={studio} />
              </If>
            </If>
          </>
        )}
      </If>
    </View>
  );
}

/** The language that is open. It opens the others, with how far each is. */
function Switcher(props: { studio: Studio; language: GameLanguage }): JSX.Element {
  const { studio } = props;
  const commands = (): Commands => {
    const { part } = studio.tongue();
    return languagesOf(studio).map((language) => {
      // Nobody translates the language of the scripts.
      const next: Tongue["part"] = language.own ? "voices" : part;
      const far = next === "voices" ? share(language.recorded, language.wanted) : share(done(language), language.progress.texts);
      return {
        label: language.name,
        about: language.damaged ? t("cannot be read") : language.own ? `${t("The language of the script")} · ${t("Voices")} ${far}` : far,
        checked: language.tag === props.language.tag,
        run: () => studio.openTongue({ part: next, tag: language.tag }),
      };
    });
  };
  return (
    <Menu
      align="start"
      commands={commands()}
      trigger={
        <View role="button" accessibilityLabel={t("Language: %{name}", { name: props.language.name })} class={`min-w-0 shrink rounded-(--radius-control) ${RING}`}>
          <ButtonFace size="sm" variant="ghost" chooses>{props.language.name}</ButtonFace>
        </View>
      }
    />
  );
}
