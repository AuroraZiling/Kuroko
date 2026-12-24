import { type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { pickDrawing } from "../files";
import { layersOf, toDraw, usualFace } from "../library/faces";
import { spaced } from "../library/items";
import { Lift, Picture } from "../library/Lift";
import type { CharacterCard } from "../native/types";
import { ListHeading } from "../shell/ListHeading";
import type { Studio } from "../studio";
import { ContextMenu, counted, IconButton, RING, Tooltip } from "../ui";
import { t } from "../words";
import { takeDrawing } from "./LayersForm";

/** The cast: who they are, how they look, and their faces to put into the script. */
export function CastList(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const cast = () => studio.snapshot().characters;
  const draw = async () => {
    const file = await pickDrawing();
    const id = file === null ? null : takeDrawing(studio, null, file);
    if (id !== null) studio.openPerson(id);
  };
  // The faces of whoever comes first are there to be seen.
  const unfolded = signal<readonly string[]>(studio.person() === null ? [] : [studio.person()!]);
  const fold = (id: string) =>
    unfolded.update((open) => (open.includes(id) ? open.filter((other) => other !== id) : [...open, id]));
  return (
    <View class="flex-1">
      <ListHeading studio={studio} title={t("Cast")} count={cast().length}>
        <IconButton icon="layers" size="sm" label={t("New character from a PSD file")} onPress={() => void draw()} />
        <IconButton icon="plus" size="sm" label={t("New character")} onPress={() => studio.making.set("character")} />
      </ListHeading>
      <If
        when={cast().length > 0}
        else={<Text class="px-4 text-note text-pretty text-faint">{t("Whoever you add is here, to be dragged into the script or onto the stage.")}</Text>}
      >
        <Text class="px-4 pb-2 text-note text-faint">{t("Drag one to the script or the stage.")}</Text>
        <Scroll class="flex-1">
          <View class="gap-1 px-2 pb-6">
            <Each of={cast()} key={(character) => character.id}>
              {(character) => (
                <Member
                  studio={studio}
                  character={character()}
                  open={unfolded().includes(character().id)}
                  onFold={() => fold(character().id)}
                />
              )}
            </Each>
          </View>
        </Scroll>
      </If>
    </View>
  );
}

interface MemberProps {
  studio: Studio;
  character: CharacterCard;
  /** Whether their faces are shown. */
  open: boolean;
  onFold: () => void;
}

function Member(props: MemberProps): JSX.Element {
  const { studio } = props;
  const name = () => props.character.name;
  const faces = () => Object.keys(props.character.expressions);
  const chosen = () => studio.carded() && studio.person() === props.character.id;
  const detail = () => {
    const missing = toDraw(props.character);
    return `${counted(faces().length, "expression")}${missing > 0 ? ` · ${t("%{missing} to draw", { missing })}` : ""}`;
  };
  return (
    <View>
      <View class={`flex-row items-center rounded-(--radius-card) pr-1.5 transition-colors duration-120 ${chosen() ? "bg-selected" : "hover:bg-hover"}`}>
        <ContextMenu
          class="min-w-0 flex-1"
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
              class={`h-14 flex-row items-center gap-3 rounded-(--radius-card) px-2 active:bg-press ${RING}`}
            >
              <Portrait studio={studio} character={props.character} />
              <View class="min-w-0 flex-1">
                <Text class={`truncate text-body text-foreground ${chosen() ? "font-semibold" : "font-medium"}`}>{name()}</Text>
                <Text class="truncate text-note text-faint">{detail()}</Text>
              </View>
            </Base>
          </Lift>
        </ContextMenu>
        <IconButton
          size="sm"
          icon={props.open ? "chevronDown" : "chevronRight"}
          label={props.open ? t("Hide %{name}'s faces", { name: name() }) : t("Show %{name}'s faces", { name: name() })}
          placement="right"
          onPress={props.onFold}
        />
      </View>
      <If when={props.open && faces().length > 0}>
        <View class="@container">
          <View class="grid grid-cols-3 gap-1 px-1 pt-1 pb-2 @min-[330px]:grid-cols-4">
            <Each of={faces()} key={(face) => face}>
              {(face) => <Face studio={studio} character={props.character} face={face()} />}
            </Each>
          </View>
        </View>
      </If>
    </View>
  );
}

/** Somebody at a glance, ringed in their color. */
export function Portrait(props: { studio: Studio; character: CharacterCard }): JSX.Element {
  const layers = () => layersOf(props.studio, props.character, usualFace(props.character));
  return (
    <View class="size-10 items-center justify-center overflow-hidden rounded-full border-2 bg-muted" style={{ borderColor: props.character.theme_color }}>
      <If when={layers().length > 0} else={<Text class="text-body font-semibold text-muted-foreground">{[...props.character.name][0] ?? "?"}</Text>}>
        <Picture layers={layers()} icon="person" face class="absolute -top-1 -left-5 h-30 w-20" />
      </If>
    </View>
  );
}

function Face(props: { studio: Studio; character: CharacterCard; face: string }): JSX.Element {
  const { studio } = props;
  const item = () => ({ kind: "character" as const, key: props.character.id, expression: props.face });
  const layers = () => layersOf(studio, props.character, props.face);
  const drawn = () => layers().length > 0;
  return (
    <Lift studio={studio} item={item()} class="min-w-0">
      <Base
        accessibilityLabel={`${props.character.name}: ${spaced(props.face)}${drawn() ? "" : t(", still to be drawn")}`}
        accessibilityHint={t("Puts it in at this line")}
        onPress={() => studio.hand.put(item())}
        class={`gap-0.5 rounded-(--radius-control) p-1 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
      >
        <Picture
          face
          layers={layers()}
          icon="person"
          class={`h-15 rounded-(--radius-control) border ${drawn() ? "border-border" : "border-dashed border-input"}`}
        />
        <Text class={`truncate text-center text-note ${drawn() ? "text-muted-foreground" : "text-faint"}`}>{spaced(props.face)}</Text>
        <Tooltip label={drawn() ? spaced(props.face) : (props.character.sprites[props.face]?.description ?? t("Still to be drawn"))} />
      </Base>
    </Lift>
  );
}
