import { type JSX, resource, signal, Text, View } from "nsh";
import { follow } from "kuroko-player-ui";

import { pickFolder, taken, usualPlace } from "../files";
import { Button, Choice, Choose, Dialog, Field, TextInput } from "../ui";
import { t } from "../words";

/** What the finished story is called. */
const EXAMPLE = "The Last Lamp on Lantern Hill";

/** A folder's name after a title: letters of every language stay. */
export function folderName(title: string): string {
  const name = title.trim().toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-");
  return name.replace(/^-+|-+$/g, "") || "new-game";
}

export interface NewGameProps {
  /** What it is to begin with; `null` while nobody asks. */
  asked: { starter: boolean } | null;
  /** The folder of the games of before. */
  near: string | null;
  onClose: () => void;
  onCreate: (folder: string, title: string, starter: boolean) => void;
}

/** What is asked before a new game is there. */
export function NewGame(props: NewGameProps): JSX.Element {
  const title = signal("");
  const starter = signal(false);
  const chosen = signal<string | null>(null);
  const usual = resource(usualPlace);
  const begin = (example: boolean) => {
    starter.set(example);
    if (example && title().trim() === "") title.set(EXAMPLE);
    if (!example && title() === EXAMPLE) title.set("");
  };
  follow(
    () => props.asked,
    (asked) => {
      if (asked === null) return;
      title.set("");
      begin(asked.starter);
    },
  );
  const place = () => chosen() ?? props.near ?? usual() ?? null;
  const folder = () => (place() === null ? null : `${place()}/${folderName(title())}`);
  // The folder that was looked at last, when something is in it.
  const full = resource(
    () => (title().trim() === "" ? null : folder()),
    async (path) => ((await taken(path)) ? path : null),
  );
  const inTheWay = () => full() != null && full() === folder();
  const elsewhere = async () => {
    const picked = await pickFolder(t("Where to keep the game"), t("Choose"), place());
    if (picked !== null) chosen.set(picked);
  };
  return (
    <Dialog
      open={props.asked !== null}
      title={t("New game")}
      action={t("Create")}
      disabled={title().trim() === "" || folder() === null || inTheWay()}
      onConfirm={() => {
        const to = folder();
        const name = title().trim();
        if (to === null || name === "") return;
        props.onClose();
        props.onCreate(to, name, starter());
      }}
      onClose={props.onClose}
    >
      <View class="gap-4">
        <Field label={t("Title")} hint={t("It can be another one later.")}>
          <TextInput label={t("Title")} autoFocus value={title()} placeholder={t("The Lighthouse Letters")} onInput={title.set} />
        </Field>
        <Field label={t("Begins with")}>
          <Choose label={t("Begins with")} class="flex-row gap-2">
            <Beginning title={t("An empty story")} hint={t("One scene, ready to be written.")} chosen={!starter()} onChoose={() => begin(false)} />
            <Beginning title={t("The example")} hint={t("A finished story to play and change.")} chosen={starter()} onChoose={() => begin(true)} />
          </Choose>
        </Field>
        <Field
          label={t("Kept in")}
          problem={inTheWay() ? t("There is a folder of that name with something in it. Take another title, or another folder.") : null}
        >
          <View class="flex-row items-center gap-3">
            <Text class="min-w-0 flex-1 text-note text-muted-foreground">{folder() ?? ""}</Text>
            <Button size="sm" icon="folder" onPress={() => void elsewhere()}>{t("Another folder")}</Button>
          </View>
        </Field>
      </View>
    </Dialog>
  );
}

function Beginning(props: { title: string; hint: string; chosen: boolean; onChoose: () => void }): JSX.Element {
  return (
    <Choice label={`${props.title}: ${props.hint}`} chosen={props.chosen} onChoose={props.onChoose} class="flex-1 gap-0.5 px-3.5 py-3">
      <Text class="text-body font-semibold text-foreground">{props.title}</Text>
      <Text class="text-note text-muted-foreground">{props.hint}</Text>
    </Choice>
  );
}
