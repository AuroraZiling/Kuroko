import { type JSX, signal, Text, View } from "nsh";
import { StudioProject } from "kuroko/studio";

import type { Studio } from "../studio";
import { Button, Popover, Suggest } from "../ui";
import { t } from "../words";
import { languagesOf, offer } from "./tongues";

const KNOWN = StudioProject.knownLanguages() as unknown as { tag: string; name: string }[];

/** One of the languages Kuroko knows, or a tag of any other. */
export function AddLanguage(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const open = signal(false);
  const wanted = signal("");
  const free = () => KNOWN.filter(({ tag }) => !languagesOf(studio).some((language) => language.tag === tag));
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
      trigger={<Button icon="plus" size="sm" onPress={() => open.set(true)}>{t("Add a language")}</Button>}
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
