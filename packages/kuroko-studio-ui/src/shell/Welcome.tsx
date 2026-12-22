import { type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base, TitleBar } from "nsh/base";

import { pickFolder, split } from "../files";
import { forgetGame, type Recent, settings } from "../settings";
import { Button, Dialog, Field, Icon, IconButton, PRESSABLE, TextInput } from "../ui";

export interface WelcomeProps {
  onOpen: (folder: string) => void;
  onCreate: (folder: string, title: string) => void;
}

/** What shows while no game is open. */
export function Welcome(props: WelcomeProps) {
  const making = signal(false);
  const open = async () => {
    const folder = await pickFolder("Open a game", "Open", parentOfLatest());
    if (folder !== null) props.onOpen(folder);
  };
  return (
    <View class="flex-1 bg-panel">
      <TitleBar class="h-11" />
      <View class="flex-1 items-center justify-center px-8 pb-16">
        <View class="w-full max-w-140 gap-8">
          <View class="gap-2">
            <View accessibilityElementsHidden class="mb-3 h-1.5 w-24 flex-row overflow-hidden rounded-full">
              <View class="flex-1 bg-foreground" />
              <View class="flex-1 bg-success" />
              <View class="flex-1 bg-accent" />
            </View>
            <Text role="header" class="text-3xl leading-tight font-semibold text-foreground">Kuroko Studio</Text>
            <Text class="text-base text-muted-foreground">Write, stage and rehearse visual novels.</Text>
          </View>
          <View class="flex-row gap-3">
            <Button size="lg" variant="primary" icon="plus" onPress={() => making.set(true)}>New game</Button>
            <Button size="lg" icon="folder" onPress={() => void open()}>Open a folder</Button>
          </View>
          <If when={settings().recents.length > 0}>
            <View class="gap-1">
              <Text role="header" class="px-3 pb-1 text-xs font-semibold text-muted-foreground">Recent games</Text>
              <Scroll class="max-h-96">
                <Each of={settings().recents} key={(recent) => recent.folder}>
                  {(recent) => <Game recent={recent()} onOpen={() => props.onOpen(recent().folder)} />}
                </Each>
              </Scroll>
            </View>
          </If>
        </View>
      </View>
      <NewGame open={making()} onClose={() => making.set(false)} onCreate={props.onCreate} />
    </View>
  );
}

const parentOfLatest = (): string | null => {
  const latest = settings().recents[0];
  return latest ? split(latest.folder).folder : null;
};

function Game(props: { recent: Recent; onOpen: () => void }): JSX.Element {
  return (
    <View class="group flex-row items-center">
      <Base
        accessibilityLabel={`Open ${props.recent.title}`}
        onPress={props.onOpen}
        class={`flex-1 flex-row items-center gap-3 rounded-(--radius-control) px-3 py-2 hover:bg-hover active:bg-press ${PRESSABLE}`}
      >
        <Icon name="book" class="tint-accent" />
        <View class="flex-1 gap-0.5">
          <Text class="truncate text-sm font-medium text-foreground">{props.recent.title}</Text>
          <Text class="truncate text-xs text-faint">{props.recent.folder}</Text>
        </View>
      </Base>
      <View class="opacity-0 transition-opacity duration-120 group-hover:opacity-100 group-focus-within:opacity-100">
        <IconButton
          icon="close"
          size="sm"
          label={`Take ${props.recent.title} off the list`}
          onPress={() => forgetGame(props.recent.folder)}
        />
      </View>
    </View>
  );
}

/** A folder's name after a title: letters of every language stay. */
export function folderName(title: string): string {
  const name = title.trim().toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-");
  return name.replace(/^-+|-+$/g, "") || "new-game";
}

function NewGame(props: { open: boolean; onClose: () => void; onCreate: WelcomeProps["onCreate"] }) {
  const title = signal("");
  const parent = signal<string | null>(null);
  const place = () => parent() ?? parentOfLatest();
  const choose = async () => {
    const folder = await pickFolder("Where to keep the game", "Choose", place());
    if (folder !== null) parent.set(folder);
  };
  const create = () => {
    const [name, folder] = [title().trim(), place()];
    if (name === "" || folder === null) return;
    props.onClose();
    props.onCreate(`${folder}/${folderName(name)}`, name);
  };
  return (
    <Dialog
      open={props.open}
      title="New game"
      action="Create"
      disabled={title().trim() === "" || place() === null}
      onConfirm={create}
      onClose={props.onClose}
    >
      <View class="gap-4">
        <Field label="Title">
          <TextInput label="Title" autoFocus value={title()} placeholder="Lantern Hill" onInput={title.set} />
        </Field>
        <Field label="Keep it in" hint={place() === null ? undefined : `${place()}/${folderName(title())}`}>
          <View class="flex-row">
            <Button icon="folder" onPress={() => void choose()}>
              {place() === null ? "Choose a folder" : "Choose another folder"}
            </Button>
          </View>
        </Field>
      </View>
    </Dialog>
  );
}
