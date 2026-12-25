import { type JSX, Scroll, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { pickDrawing } from "../files";
import { toDraw } from "../library/faces";
import { Lift } from "../library/Lift";
import type { CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import { ContextMenu, counted, Heading, IconButton, RING } from "../ui";
import { t } from "../words";
import { Portrait } from "./Faces";
import { takeDrawing } from "./LayersForm";

/** The cast: who they are, and how they look. */
export function CastList(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const cast = () => studio.snapshot().characters;
  const draw = async () => {
    const file = await pickDrawing();
    const id = file === null ? null : takeDrawing(studio, null, file);
    if (id !== null) studio.openPerson(id);
  };
  return (
    <View class="flex-1">
      <Heading title={t("Cast")}>
        <IconButton icon="layers" size="sm" label={t("New character from a PSD file")} onPress={() => void draw()} />
        <IconButton icon="plus" size="sm" label={t("New character")} onPress={() => studio.making.set("character")} />
      </Heading>
      <If
        when={cast().length > 0}
        else={<Text class="px-4 text-note text-pretty text-faint">{t("Whoever you add is here, to be put into the script or onto the stage.")}</Text>}
      >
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
        { label: t("Put in at this line"), icon: "enter", run: () => studio.hand.put({ kind: "character", key: props.character.id }) },
        null,
        { label: t("Remove"), icon: "trash", danger: true, run: () => studio.remove(props.character.file, name()) },
      ]}
    >
      <Lift studio={studio} item={{ kind: "character", key: props.character.id }}>
        <Base
          accessibilityLabel={`${name()}, ${detail()}`}
          accessibilityState={{ selected: chosen() }}
          onPress={() => studio.openPerson(props.character.id)}
          class={`h-14 flex-row items-center gap-3 rounded-(--radius-card) px-2 transition-colors duration-120 ${RING} ${chosen() ? "bg-selected" : "hover:bg-hover active:bg-press"}`}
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
