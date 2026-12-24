import { type JSX, Scroll, signal, Text, View } from "nsh";
import { StudioProject } from "kuroko/studio";

import type { GameLanguage } from "../native/types";
import { ListHeading } from "../shell/ListHeading";
import type { Studio, Tongue } from "../studio";
import { Button, IconButton, Popover, Row, Suggest } from "../ui";
import { t } from "../words";
import { done, languagesOf, offer, share } from "./tongues";

const KNOWN = StudioProject.knownLanguages() as unknown as { tag: string; name: string }[];

/** What the game is told in: how much there is to read, the translations, and the voices. */
export function LanguageList(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const { tongue } = studio;
  const all = () => languagesOf(studio);
  const others = () => all().filter(({ own }) => !own);
  const open = (part: Tongue["part"], tag = "") => tongue.set({ part, tag });
  const at = (part: Tongue["part"], tag: string) => tongue().part === part && tongue().tag === tag;
  return (
    <View class="flex-1">
      <ListHeading studio={studio} title={t("Languages")}>
        <AddLanguage studio={studio} languages={all()} />
      </ListHeading>
      <Scroll class="flex-1">
        <View class="gap-4 px-2 pb-6">
          <Row icon="chart" title={t("Numbers")} selected={tongue().part === "numbers"} onPress={() => open("numbers")} />
          <Group title={t("Translations")}>
            <If
              when={others().length > 0}
              else={<Text class="px-2 text-note text-pretty text-faint">{t("The game speaks one language. Add another to translate it.")}</Text>}
            >
              <Each of={others()} key={({ tag }) => tag}>
                {(language) => (
                  <Row
                    title={language().name}
                    detail={language().damaged ? t("cannot be read") : share(done(language()), language().progress.texts)}
                    mark={language().damaged ? "error" : language().progress.outdated > 0 ? "warning" : undefined}
                    markLabel={language().damaged ? t("cannot be read") : language().progress.outdated > 0 ? t("the script has changed") : undefined}
                    selected={at("texts", language().tag)}
                    onPress={() => open("texts", language().tag)}
                  />
                )}
              </Each>
            </If>
          </Group>
          <Group title={t("Voices")}>
            <Each of={all()} key={({ tag }) => tag}>
              {(language) => (
                <Row
                  title={language().name}
                  detail={language().wanted > 0 ? share(language().recorded, language().wanted) : undefined}
                  selected={at("voices", language().tag)}
                  onPress={() => open("voices", language().tag)}
                />
              )}
            </Each>
          </Group>
        </View>
      </Scroll>
    </View>
  );
}

function Group(props: { title: string; children: JSX.Element }): JSX.Element {
  return (
    <View class="gap-0.5">
      <Text role="header" class="px-2 pb-1 text-note font-semibold text-muted-foreground">{props.title}</Text>
      {props.children}
    </View>
  );
}

/** One of the languages Kuroko knows, or a tag of any other. */
function AddLanguage(props: { studio: Studio; languages: readonly GameLanguage[] }): JSX.Element {
  const { studio } = props;
  const open = signal(false);
  const wanted = signal("");
  const free = () => KNOWN.filter(({ tag }) => !props.languages.some((language) => language.tag === tag));
  const add = () => {
    const tag = wanted().trim();
    if (!offer(studio, tag, true)) return;
    open.set(false);
    wanted.set("");
    studio.tongue.set({ part: "texts", tag });
  };
  return (
    <Popover
      label={t("Add a language")}
      align="end"
      open={open()}
      onOpenChange={open.set}
      trigger={<IconButton icon="plus" size="sm" label={t("Add a language")} onPress={() => open.set(true)} />}
    >
      <View class="w-72 gap-3">
        <Suggest
          label={t("Language")}
          placeholder={t("Choose one, or type its tag")}
          options={free().map(({ tag, name }) => ({ value: tag, title: `${name} (${tag})` }))}
          value={wanted()}
          onChange={wanted.set}
        />
        <Text class="text-note text-pretty text-faint">{t("Players can choose it from then on. What is not translated shows in the language of the script.")}</Text>
        <Button variant="primary" size="sm" class="self-end" disabled={!/^[A-Za-z]{2,3}(-[A-Za-z0-9]{1,8})*$/.test(wanted().trim())} onPress={add}>
          {t("Add")}
        </Button>
      </View>
    </Popover>
  );
}
