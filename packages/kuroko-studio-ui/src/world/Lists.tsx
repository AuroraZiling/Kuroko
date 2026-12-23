import { type JSX, Scroll, View } from "nsh";

import type { CharacterCard } from "../native/types";
import { ListHeading } from "../shell/ListHeading";
import type { Studio } from "../studio";
import { ContextMenu, IconButton, Row } from "../ui";

/** The cast, by name. */
export function CastList(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const cast = () => studio.snapshot().characters;
  const missing = (character: CharacterCard) =>
    Object.values(character.sprites).filter((sprite) => sprite.layers.length === 0 || sprite.missing.length > 0).length;
  return (
    <View class="flex-1">
      <ListHeading studio={studio} title="Cast" count={cast().length}>
        <IconButton icon="plus" size="sm" label="New character" onPress={() => studio.making.set("character")} />
      </ListHeading>
      <Scroll class="flex-1">
        <View class="gap-0.5 px-2 pb-3">
          <Each of={cast()} key={(character) => character.id}>
            {(character) => (
              <ContextMenu
                commands={[
                  { label: "Open", icon: "person", run: () => studio.person.set(character().id) },
                  null,
                  { label: "Remove", icon: "trash", danger: true, run: () => studio.remove(character().file, character().name) },
                ]}
              >
                <Row
                  title={character().name}
                  detail={missing(character()) > 0 ? `${missing(character())} to draw` : undefined}
                  swatch={character().theme_color}
                  selected={studio.person() === character().id}
                  onPress={() => studio.person.set(character().id)}
                />
              </ContextMenu>
            )}
          </Each>
        </View>
      </Scroll>
    </View>
  );
}

/** The writer's notes: pages in Markdown. */
export function NoteList(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const pages = () => studio.snapshot().lore;
  return (
    <View class="flex-1">
      <ListHeading studio={studio} title="Notes" count={pages().length}>
        <IconButton icon="plus" size="sm" label="New page" onPress={() => studio.making.set("page")} />
      </ListHeading>
      <Scroll class="flex-1">
        <View class="gap-0.5 px-2 pb-3">
          <Each of={pages()} key={(page) => page.file}>
            {(page) => (
              <ContextMenu
                commands={[
                  { label: "Open", icon: "book", run: () => studio.page.set(page().file) },
                  null,
                  { label: "Remove", icon: "trash", danger: true, run: () => studio.remove(page().file, page().title) },
                ]}
              >
                <Row
                  title={page().title}
                  detail={page().tags.join(", ")}
                  icon="book"
                  selected={studio.page() === page().file}
                  mark={studio.snapshot().unsaved.includes(page().file) ? "unsaved" : undefined}
                  markLabel="unsaved"
                  onPress={() => studio.page.set(page().file)}
                />
              </ContextMenu>
            )}
          </Each>
        </View>
      </Scroll>
    </View>
  );
}
