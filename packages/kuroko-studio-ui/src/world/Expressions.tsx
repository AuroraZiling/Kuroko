import { type Accessor, Image, type JSX, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { droppedFiles, pickAsset, split } from "../files";
import type { CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import { type Commands, ContextMenu, Dialog, Field, Icon, Menu, RING, TextInput } from "../ui";

/** An expression's key after a word or a file's name. */
export function expressionKey(text: string): string {
  const key = text.trim().toLowerCase().replace(/[^\p{L}\p{N}.-]+/gu, "_");
  return key.replace(/^_+|_+$/g, "");
}

const FILES = "border-accent bg-chosen";

/** The faces of a character: a grid that takes pictures dropped on it. */
export function Expressions(props: { studio: Studio; character: Accessor<CharacterCard> }): JSX.Element {
  const { studio, character } = props;
  const asked = signal<{ kind: "add" } | { kind: "describe"; key: string } | null>(null);
  const words = signal("");
  const over = signal<string | null>(null);

  const path = (key: string) => ["expressions", key];
  const take = (key: string, files: string[]) => {
    over.set(null);
    if (files[0]) studio.importExpression(character().id, key, files[0]);
  };
  /** Pictures dropped beside the cards are expressions named after their files. */
  const add = (files: string[]) => {
    over.set(null);
    for (const file of files) {
      const name = split(file).name;
      const key = expressionKey(name.slice(0, name.lastIndexOf(".")));
      if (key !== "") studio.importExpression(character().id, key, file);
    }
  };
  const pick = async (key: string) => {
    const file = await pickAsset("sprite");
    if (file !== null) studio.importExpression(character().id, key, file);
  };
  const describe = (key: string) => {
    words.set(character().sprites[key]?.description ?? "");
    asked.set({ kind: "describe", key });
  };
  const commands = (key: string): Commands => [
    { label: "Import a picture…", icon: "image", run: () => void pick(key) },
    { label: "Describe for the artist…", icon: "paragraph", run: () => describe(key) },
    null,
    { label: "Remove", icon: "trash", danger: true, run: () => studio.setCharacter(character().id, path(key), null) },
  ];
  const confirm = () => {
    const question = asked();
    asked.set(null);
    if (question?.kind === "add") {
      const key = expressionKey(words());
      if (key !== "") studio.setCharacter(character().id, path(key), { placeholder: `${character().name}, ${words().trim()}` });
    } else if (question?.kind === "describe") {
      studio.setCharacter(character().id, path(question.key), { placeholder: words().trim() });
    }
  };

  return (
    <View
      testID="expressions"
      onFileDragEnter={() => over.set("")}
      onFileDragLeave={() => over() === "" && over.set(null)}
      onFileDrop={({ uris }) => add(droppedFiles(uris))}
      class={`-m-2 flex-row flex-wrap gap-3 rounded-(--radius-card) border border-dashed p-2 transition-colors duration-120 ${over() === "" ? FILES : "border-transparent"}`}
    >
      <Each of={Object.keys(character().expressions)} key={(key) => key}>
        {(key) => {
          const sprite = () => character().sprites[key()];
          const drawn = () => (sprite()?.layers.length ?? 0) > 0;
          return (
            <ContextMenu commands={commands(key())}>
              <View
                onFileDragEnter={() => over.set(key())}
                onFileDragLeave={() => over() === key() && over.set(null)}
                onFileDrop={({ uris }) => take(key(), droppedFiles(uris))}
                class={`group w-36 overflow-hidden rounded-(--radius-card) border transition-colors duration-120 ${over() === key() ? FILES : drawn() ? "border-border bg-card" : "border-dashed border-input"}`}
              >
                <Base
                  accessibilityLabel={`${key()}, ${drawn() ? "drawn" : "to draw"}`}
                  onPress={() => (drawn() ? void pick(key()) : describe(key()))}
                  class={`h-44 rounded-(--radius-card) ${RING}`}
                >
                  <If
                    when={drawn()}
                    else={
                      <View class="flex-1 items-center justify-center gap-2 p-3">
                        <Icon name="image" size="lg" class="tint-faint" />
                        <Text class="line-clamp-4 text-center text-xs leading-4 text-muted-foreground">
                          {sprite()?.description ?? "Drop a picture here"}
                        </Text>
                      </View>
                    }
                  >
                    <View class="flex-1 bg-muted">
                      <Each of={sprite()?.layers ?? []} key={(layer) => layer}>
                        {(layer) => <Image src={studio.url(layer())} class="absolute inset-0 object-contain" />}
                      </Each>
                    </View>
                  </If>
                </Base>
                <View class="h-9 flex-row items-center gap-1 border-t border-border pr-1 pl-2.5">
                  <Text class="flex-1 truncate text-sm font-medium text-foreground">{key()}</Text>
                  <Menu
                    align="end"
                    commands={commands(key())}
                    trigger={
                      <View
                        accessibilityLabel={`What to do with ${key()}`}
                        class={`size-6 items-center justify-center rounded-(--radius-control) hover:bg-hover active:bg-press ${RING}`}
                      >
                        <Icon name="more" size="sm" />
                      </View>
                    }
                  />
                </View>
              </View>
            </ContextMenu>
          );
        }}
      </Each>
      <Base
        accessibilityLabel="Add an expression"
        onPress={() => {
          words.set("");
          asked.set({ kind: "add" });
        }}
        class={`w-36 self-stretch items-center justify-center gap-2 rounded-(--radius-card) border border-dashed border-input transition-colors duration-120 hover:border-accent hover:bg-hover active:bg-press ${RING}`}
      >
        <Icon name="plus" size="lg" class="tint-faint" />
        <Text class="text-center text-xs leading-4 text-muted-foreground">Add an expression{"\n"}or drop pictures</Text>
      </Base>
      <Dialog
        open={asked() !== null}
        title={asked()?.kind === "describe" ? "What should it show?" : "New expression"}
        message={asked()?.kind === "describe" ? "The stage shows these words until there is a picture." : undefined}
        action={asked()?.kind === "describe" ? "Describe" : "Add"}
        disabled={words().trim() === ""}
        onClose={() => asked.set(null)}
        onConfirm={confirm}
      >
        <If
          when={asked()?.kind === "describe"}
          else={
            <Field label="Name" hint="Scripts use it after the speaker, as in **Rin** (smile): …">
              <TextInput label="Name" autoFocus value={words()} placeholder="smile" onInput={words.set} />
            </Field>
          }
        >
          <TextInput label="Description" autoFocus rows={3} value={words()} onInput={words.set} />
        </If>
      </Dialog>
    </View>
  );
}

/** The button that opens a character's own commands. */
export function MoreButton(props: { label: string; commands: Commands }): JSX.Element {
  return (
    <Menu
      align="end"
      commands={props.commands}
      trigger={
        <View
          accessibilityLabel={props.label}
          class={`size-7 items-center justify-center rounded-(--radius-control) hover:bg-hover active:bg-press ${RING}`}
        >
          <Icon name="more" />
        </View>
      }
    />
  );
}
