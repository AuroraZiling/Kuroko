import { type JSX, Scroll, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { keyFor, pickDrawing, split } from "../files";
import { toDraw } from "../library/faces";
import { Lift } from "../library/Lift";
import type { CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import { ContextMenu, counted, Heading, IconButton, OPEN, RING, searching, SHUT, TextInput, Unfound } from "../ui";
import { t } from "../words";
import { Portrait } from "./Faces";
import { takeDrawing } from "./LayersForm";

/** From how many people on they can be searched. */
const MANY = 9;

/** The cast: who they are, and how they look. */
export function CastList(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const everybody = () => studio.snapshot().characters;
  const { query: wanted, ref, clear } = searching();
  const searched = () => everybody().length > MANY;
  /** By every name they go by. */
  const cast = () => {
    const words = searched() ? wanted().trim().toLowerCase() : "";
    if (words === "") return everybody();
    return everybody().filter(({ id, name, aliases }) => [id, name, ...aliases].some((known) => known.toLowerCase().includes(words)));
  };
  const draw = async () => {
    const file = await pickDrawing();
    if (file === null) return;
    const take = (id: string | null) => {
      const whose = takeDrawing(studio, id, file);
      if (whose !== null) studio.openPerson(whose);
    };
    // A drawing named after somebody who is there is not a new character.
    const { name } = split(file);
    const known = studio.character(keyFor(name.slice(0, name.lastIndexOf("."))));
    if (known === undefined) return take(null);
    studio.question.set({
      title: t("%{name} is there already", { name: known.name }),
      message: t("%{file} is called like them. Their layers become those of the drawing; the other pictures stay. For somebody new, give the file another name.", { file: name }),
      action: t("Draw %{name} with it", { name: known.name }),
      cancel: t("Cancel"),
      mine: () => take(known.id),
    });
  };
  return (
    <View class="flex-1">
      <Heading title={t("Cast")}>
        <IconButton icon="layers" size="sm" label={t("New character from a PSD file")} onPress={() => void draw()} />
        <IconButton icon="plus" size="sm" label={t("New character")} onPress={() => studio.making.set("character")} />
      </Heading>
      <If
        when={everybody().length > 0}
        else={<Text class="px-4 text-note text-pretty text-faint">{t("Whoever you add is here, to be put into the script or onto the stage.")}</Text>}
      >
        <If when={searched()}>
          <View class="px-2 pb-2">
            <TextInput icon="search" label={t("Find somebody")} ref={ref} placeholder={t("Find")} value={wanted()} onInput={wanted.set} />
          </View>
        </If>
        <If when={cast().length === 0}>
          <Unfound title={t("Nobody is called that.")} onClear={clear} class="px-4 pb-2" />
        </If>
        <Scroll class="flex-1">
          <View class="gap-1 px-2 pb-6">
            <Each of={cast()} key={(character) => character.id}>
              {(character) => <Member studio={studio} character={character()} />}
            </Each>
          </View>
        </Scroll>
      </If>
    </View>
  );
}

function Member(props: { studio: Studio; character: CharacterCard }): JSX.Element {
  const { studio } = props;
  const name = () => props.character.name;
  const chosen = () => studio.person() === props.character.id;
  const detail = () => {
    const missing = toDraw(props.character);
    const faces = counted(Object.keys(props.character.expressions).length, "expression");
    return `${faces}${missing > 0 ? ` · ${t("%{missing} to draw", { missing })}` : ""}`;
  };
  return (
    <ContextMenu
      commands={[
        { label: t("Open"), icon: "person", run: () => studio.openPerson(props.character.id) },
        { label: t("Insert at this line"), icon: "plus", run: () => studio.hand.put({ kind: "character", key: props.character.id }) },
        null,
        { label: t("Remove"), icon: "trash", danger: true, run: () => studio.remove(props.character.file, name()) },
      ]}
    >
      <Lift studio={studio} item={{ kind: "character", key: props.character.id }}>
        <Base
          accessibilityLabel={`${name()}, ${detail()}`}
          accessibilityState={{ selected: chosen() }}
          onPress={() => studio.openPerson(props.character.id)}
          class={`h-14 flex-row items-center gap-3 rounded-(--radius-card) px-2 transition-colors duration-120 ${RING} ${chosen() ? OPEN : SHUT}`}
        >
          <Portrait studio={studio} character={props.character} />
          <View class="min-w-0 flex-1">
            <Text class={`truncate text-body text-foreground ${chosen() ? "font-semibold" : "font-medium"}`}>{name()}</Text>
            <Text class="truncate text-note text-faint">{detail()}</Text>
          </View>
        </Base>
      </Lift>
    </ContextMenu>
  );
}
