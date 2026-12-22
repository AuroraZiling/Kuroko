import { type JSX, Scroll, signal, View } from "nsh";

import type { CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import { ContextMenu, counted, Dialog, Empty, Field, Heading, IconButton, Row, TextInput, ColorInput } from "../ui";

/** Colors for characters who have none of their own yet, apart from one another on a dark stage. */
const COLORS = ["#f472b6", "#60a5fa", "#fbbf24", "#34d399", "#c084fc", "#fb7185", "#22d3ee", "#a3e635"];

/** The cast, by name. */
export function CastList(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const making = signal(false);
  const name = signal("");
  const color = signal(COLORS[0]!);
  const cast = () => studio.snapshot().characters;
  const chosen = (character: CharacterCard) => {
    const topic = studio.topic();
    return topic.kind === "character" && topic.id === character.id;
  };
  const missing = (character: CharacterCard) =>
    Object.values(character.sprites).filter((sprite) => sprite.layers.length === 0 || sprite.missing.length > 0).length;
  const begin = () => {
    name.set("");
    color.set(COLORS[cast().length % COLORS.length]!);
    making.set(true);
  };
  return (
    <View class="flex-1">
      <Heading title={counted(cast().length, "character")}>
        <IconButton icon="plus" size="sm" label="New character" onPress={begin} />
      </Heading>
      <If when={cast().length === 0}>
        <Empty icon="person" title="Nobody is here yet" hint="Every speaker needs a card with a name and a color." />
      </If>
      <Scroll class={cast().length === 0 ? "hidden" : "flex-1"}>
        <View class="gap-px px-1.5 pb-3">
          <Each of={cast()} key={(character) => character.id}>
            {(character) => (
              <ContextMenu
                commands={[
                  { label: "Open", icon: "person", run: () => studio.topic.set({ kind: "character", id: character().id }) },
                  null,
                  { label: "Remove", icon: "trash", danger: true, run: () => studio.remove(character().file, character().name) },
                ]}
              >
                <Row
                  title={character().name}
                  detail={missing(character()) > 0 ? `${missing(character())} to draw` : undefined}
                  swatch={character().theme_color}
                  selected={chosen(character())}
                  onPress={() => studio.topic.set({ kind: "character", id: character().id })}
                />
              </ContextMenu>
            )}
          </Each>
        </View>
      </Scroll>
      <Dialog
        open={making()}
        title="New character"
        action="Create"
        disabled={name().trim() === ""}
        onClose={() => making.set(false)}
        onConfirm={() => {
          making.set(false);
          studio.addCharacter(name().trim(), color());
        }}
      >
        <View class="gap-4">
          <Field label="Name">
            <TextInput label="Name" autoFocus value={name()} placeholder="Rin" onInput={name.set} />
          </Field>
          <Field label="Color" hint="It tints the nameplate and the placeholders.">
            <ColorInput label="Color" value={color()} onChange={color.set} />
          </Field>
        </View>
      </Dialog>
    </View>
  );
}

/** The pages of the lorebook. */
export function LoreList(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const making = signal(false);
  const title = signal("");
  const pages = () => studio.snapshot().lore;
  const chosen = (file: string) => {
    const topic = studio.topic();
    return topic.kind === "page" && topic.id === file;
  };
  return (
    <View class="flex-1">
      <Heading title={counted(pages().length, "page")}>
        <IconButton
          icon="plus"
          size="sm"
          label="New page"
          onPress={() => {
            title.set("");
            making.set(true);
          }}
        />
      </Heading>
      <If when={pages().length === 0}>
        <Empty icon="book" title="The lorebook is empty" hint="Keep places, rules and history here. Players never see it." />
      </If>
      <Scroll class={pages().length === 0 ? "hidden" : "flex-1"}>
        <View class="gap-px px-1.5 pb-3">
          <Each of={pages()} key={(page) => page.file}>
            {(page) => (
              <ContextMenu
                commands={[
                  { label: "Open", icon: "book", run: () => studio.topic.set({ kind: "page", id: page().file }) },
                  null,
                  { label: "Remove", icon: "trash", danger: true, run: () => studio.remove(page().file, page().title) },
                ]}
              >
                <Row
                  title={page().title}
                  detail={page().tags.join(", ")}
                  icon="book"
                  selected={chosen(page().file)}
                  mark={studio.snapshot().unsaved.includes(page().file) ? "unsaved" : undefined}
                  markLabel="unsaved"
                  onPress={() => studio.topic.set({ kind: "page", id: page().file })}
                />
              </ContextMenu>
            )}
          </Each>
        </View>
      </Scroll>
      <Dialog
        open={making()}
        title="New page"
        action="Create"
        disabled={title().trim() === ""}
        onClose={() => making.set(false)}
        onConfirm={() => {
          making.set(false);
          studio.addPage(title().trim());
        }}
      >
        <Field label="Title">
          <TextInput label="Title" autoFocus value={title()} placeholder="The post office" onInput={title.set} />
        </Field>
      </Dialog>
    </View>
  );
}
