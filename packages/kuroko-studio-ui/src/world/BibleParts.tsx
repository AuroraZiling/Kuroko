import { type JSX, Scroll, Text, View } from "nsh";

import { filesOf } from "../library/Files";
import { type FileKind, PICTURES, PROGRAMS, SOUNDS } from "../library/items";
import type { Section, Studio } from "../studio";
import { Row } from "../ui";
import { t, told, w } from "../words";

const GROUPS: { title: string; sections: { section: Section; title: string }[] }[] = [
  {
    title: w("Story"),
    sections: [
      { section: "cast", title: w("Cast") },
      { section: "notes", title: w("Notes") },
    ],
  },
  {
    title: w("Media"),
    sections: [
      { section: "pictures", title: w("Pictures") },
      { section: "sound", title: w("Sound") },
    ],
  },
  {
    title: w("System"),
    sections: [
      { section: "variables", title: w("Variables") },
      { section: "languages", title: w("Languages") },
    ],
  },
];

/** What the game is made of, by name, with how much there is of it, or is to be. */
export function BibleParts(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const files = (kinds: readonly FileKind[]) => kinds.reduce((sum, kind) => sum + filesOf(studio, kind).length, 0);
  const count = (section: Section): number => {
    const { characters, lore, glossary, manifest } = studio.snapshot();
    switch (section) {
      case "cast":
        return characters.length;
      case "notes":
        return lore.length + glossary.length;
      case "pictures":
        return files([...PICTURES, ...PROGRAMS]);
      case "sound":
        return files(SOUNDS);
      case "variables":
        return Object.keys(manifest.variables).length + Object.keys(manifest.persistent_variables).length;
      case "languages":
        return studio.ask<readonly unknown[]>((project) => project.languages()).length;
    }
  };
  return (
    <Scroll class="flex-1 bg-background">
      <View role="group" accessibilityLabel={t("Parts of the game")} class="gap-5 px-2 pt-3 pb-6">
        <Each of={told(GROUPS)} key={({ title }) => title}>
          {(group) => (
            <View class="gap-0.5">
              <Text role="header" class="px-2.5 pb-1 text-note font-medium text-faint">{group().title}</Text>
              <Each of={told(group().sections)} key={({ section }) => section}>
                {(item) => (
                  <Row
                    title={item().title}
                    detail={`${count(item().section) || ""}`}
                    selected={studio.section() === item().section}
                    onPress={() => studio.open(item().section)}
                  />
                )}
              </Each>
            </View>
          )}
        </Each>
      </View>
    </Scroll>
  );
}
