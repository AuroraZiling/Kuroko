import { type JSX, Scroll, Text, View } from "nsh";

import { type FileKind, PICTURES, PROGRAMS, SOUNDS } from "../library/items";
import { filesIn } from "../library/shown";
import type { Section, Studio } from "../studio";
import { Row } from "../ui";
import { t, told, w } from "../words";
import { collectionTitle } from "./records";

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
  const files = (kinds: readonly FileKind[]) => filesIn(studio.snapshot(), kinds);
  const count = (section: Section): number => {
    const { characters, lore, glossary, manifest, collections } = studio.snapshot();
    switch (section) {
      case "cast":
        return characters.length;
      case "notes":
        return lore.length + glossary.length;
      case "records":
        return collections.reduce((sum, { records }) => sum + records.length, 0);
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
              {/* What the game's own screens show is a part of its story too, by the names it has there. */}
              <If when={group().sections.some(({ section }) => section === "cast")}>
                <Each of={studio.snapshot().collections} key={({ name }) => name}>
                  {(collection) => (
                    <Row
                      title={collectionTitle(collection())}
                      detail={`${collection().records.length || ""}`}
                      signs={collection().damaged.length > 0 ? [{ icon: "warning", tint: "tint-warning", label: t("Something here cannot be read") }] : undefined}
                      selected={studio.section() === "records" && studio.collection() === collection().name}
                      onPress={() => studio.openRecord(collection().name)}
                    />
                  )}
                </Each>
              </If>
            </View>
          )}
        </Each>
      </View>
    </Scroll>
  );
}
