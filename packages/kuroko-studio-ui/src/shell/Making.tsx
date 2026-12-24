import { type JSX, signal, View } from "nsh";
import { follow } from "kuroko-player-ui";

import { colorsOf } from "../look/colors";
import type { Made, Studio } from "../studio";
import { ColorInput, Dialog, Field, TextInput } from "../ui";
import { t } from "../words";

/** Colors for characters who have none of their own yet, apart from one another on a dark stage. */
const COLORS = ["#f472b6", "#60a5fa", "#fbbf24", "#34d399", "#c084fc", "#fb7185", "#22d3ee", "#a3e635"];

/** What is asked before something new is there, wherever it was asked for. */
export function Making(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  return (
    <>
      <Titled studio={studio} made="scene" title={t("New scene")} placeholder={t("The last train")} onCreate={(title) => studio.addScene(title)} />
      <Titled studio={studio} made="page" title={t("New page")} placeholder={t("The post office")} onCreate={(title) => studio.addPage(title)} />
      <Titled studio={studio} made="entry" title={t("New glossary entry")} placeholder={t("Night mail")} onCreate={(title) => studio.addEntry(title)} />
      <Titled studio={studio} made="movement" title={t("New movement")} placeholder={t("Nod")} onCreate={(title) => studio.addAnimation(title)} />
      <Somebody studio={studio} />
    </>
  );
}

interface TitledProps {
  studio: Studio;
  made: Made;
  title: string;
  placeholder: string;
  onCreate: (title: string) => void;
}

/** Something that has only a title at first. */
function Titled(props: TitledProps): JSX.Element {
  const { making } = props.studio;
  const title = signal("");
  const open = () => making() === props.made;
  follow(open, (now) => now && title.set(""));
  return (
    <Dialog
      open={open()}
      title={props.title}
      action={t("Create")}
      disabled={title().trim() === ""}
      onClose={() => making.set(null)}
      onConfirm={() => {
        making.set(null);
        props.onCreate(title().trim());
      }}
    >
      <Field label={t("Title")}>
        <TextInput label={t("Title")} autoFocus value={title()} placeholder={props.placeholder} onInput={title.set} />
      </Field>
    </Dialog>
  );
}

function Somebody(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const name = signal("");
  const color = signal(COLORS[0]!);
  const open = () => studio.making() === "character";
  follow(open, (now) => {
    if (!now) return;
    name.set("");
    color.set(COLORS[studio.snapshot().characters.length % COLORS.length]!);
  });
  return (
    <Dialog
      open={open()}
      title={t("New character")}
      action={t("Create")}
      disabled={name().trim() === ""}
      onClose={() => studio.making.set(null)}
      onConfirm={() => {
        studio.making.set(null);
        studio.addCharacter(name().trim(), color());
      }}
    >
      <View class="gap-4">
        <Field label={t("Name")}>
          <TextInput label={t("Name")} autoFocus value={name()} placeholder={t("Rin")} onInput={name.set} />
        </Field>
        <Field label={t("Color")} hint={t("It tints the nameplate and the placeholders.")}>
          <ColorInput label={t("Color")} swatches={colorsOf(studio.snapshot())} value={color()} onChange={color.set} />
        </Field>
      </View>
    </Dialog>
  );
}
