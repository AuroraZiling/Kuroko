import { type JSX, signal, View } from "nsh";
import { follow } from "kuroko-player-ui";

import { colorsOf, freshColor } from "../look/colors";
import type { Made, Studio } from "../studio";
import { ColorInput, Dialog, Field, TextInput } from "../ui";
import { t } from "../words";
import { AddRecord } from "../world/AddRecord";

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
      <AddRecord studio={studio} />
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
  follow(open, (now) => {
    if (!now) return;
    title.set(props.studio.called());
    props.studio.called.set("");
  });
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
  const color = signal(freshColor(0));
  const open = () => studio.making() === "character";
  follow(open, (now) => {
    if (!now) return;
    name.set(studio.called());
    studio.called.set("");
    color.set(freshColor(studio.snapshot().characters.length));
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
