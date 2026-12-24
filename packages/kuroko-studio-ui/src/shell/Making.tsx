import { type JSX, signal, View } from "nsh";
import { follow } from "kuroko-player-ui";

import { colorsOf } from "../look/colors";
import type { Made, Studio } from "../studio";
import { ColorInput, Dialog, Field, TextInput } from "../ui";

/** Colors for characters who have none of their own yet, apart from one another on a dark stage. */
const COLORS = ["#f472b6", "#60a5fa", "#fbbf24", "#34d399", "#c084fc", "#fb7185", "#22d3ee", "#a3e635"];

/** What is asked before something new is there, wherever it was asked for. */
export function Making(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  return (
    <>
      <Titled studio={studio} made="scene" title="New scene" placeholder="The last train" onCreate={(title) => studio.addScene(title)} />
      <Titled studio={studio} made="page" title="New page" placeholder="The post office" onCreate={(title) => studio.addPage(title)} />
      <Titled studio={studio} made="entry" title="New glossary entry" placeholder="Night mail" onCreate={(title) => studio.addEntry(title)} />
      <Titled studio={studio} made="movement" title="New movement" placeholder="Nod" onCreate={(title) => studio.addAnimation(title)} />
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
      action="Create"
      disabled={title().trim() === ""}
      onClose={() => making.set(null)}
      onConfirm={() => {
        making.set(null);
        props.onCreate(title().trim());
      }}
    >
      <Field label="Title">
        <TextInput label="Title" autoFocus value={title()} placeholder={props.placeholder} onInput={title.set} />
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
      title="New character"
      action="Create"
      disabled={name().trim() === ""}
      onClose={() => studio.making.set(null)}
      onConfirm={() => {
        studio.making.set(null);
        studio.addCharacter(name().trim(), color());
      }}
    >
      <View class="gap-4">
        <Field label="Name">
          <TextInput label="Name" autoFocus value={name()} placeholder="Rin" onInput={name.set} />
        </Field>
        <Field label="Color" hint="It tints the nameplate and the placeholders.">
          <ColorInput label="Color" swatches={colorsOf(studio.snapshot())} value={color()} onChange={color.set} />
        </Field>
      </View>
    </Dialog>
  );
}
