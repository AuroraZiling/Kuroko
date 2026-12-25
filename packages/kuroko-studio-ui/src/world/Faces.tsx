import { type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { layersOf, usualFace } from "../library/faces";
import { spaced } from "../library/items";
import { Lift, Picture } from "../library/Lift";
import type { CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import { Button, ContextMenu, Icon, IconButton, RING, Tooltip } from "../ui";
import { t } from "../words";

/** Everybody's faces beside the script: pressed or dragged, one is in it. */
export function Faces(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const cast = () => studio.snapshot().characters;
  // Those of whoever comes first are there to be seen.
  const unfolded = signal<readonly string[]>(cast().slice(0, 2).map(({ id }) => id));
  const fold = (id: string) =>
    unfolded.update((open) => (open.includes(id) ? open.filter((other) => other !== id) : [...open, id]));
  return (
    <If
      when={cast().length > 0}
      else={
        <View class="items-start gap-3 px-4 pt-1">
          <Text class="text-note text-pretty text-faint">{t("Whoever you add is here, to be put into the script or onto the stage.")}</Text>
          <Button size="sm" icon="plus" onPress={() => studio.making.set("character")}>{t("New character")}</Button>
        </View>
      }
    >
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
  return (
    <View>
      <View class="flex-row items-center rounded-(--radius-card) pr-1 transition-colors duration-120 hover:bg-hover">
        <ContextMenu
          class="min-w-0 flex-1"
          commands={[
            { label: t("Put in at this line"), icon: "enter", run: () => studio.hand.put({ kind: "character", key: props.character.id }) },
            { label: t("Open %{name}'s card", { name: name() }), icon: "person", run: () => studio.openPerson(props.character.id) },
          ]}
        >
          <Lift studio={studio} item={{ kind: "character", key: props.character.id }}>
            <Base
              accessibilityLabel={props.open ? t("Hide %{name}'s faces", { name: name() }) : t("Show %{name}'s faces", { name: name() })}
              accessibilityState={{ expanded: props.open }}
              onPress={props.onFold}
              class={`h-11 flex-row items-center gap-2 rounded-(--radius-card) pr-1 pl-1 active:bg-press ${RING}`}
            >
              <Icon name={props.open ? "chevronDown" : "chevronRight"} size="xs" class="tint-faint" />
              <Portrait studio={studio} character={props.character} size="sm" />
              <Text class="min-w-0 flex-1 truncate text-body font-medium text-foreground">{name()}</Text>
            </Base>
          </Lift>
        </ContextMenu>
        <IconButton
          size="sm"
          icon="person"
          label={t("Open %{name}'s card", { name: name() })}
          placement="right"
          onPress={() => studio.openPerson(props.character.id)}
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
export function Portrait(props: { studio: Studio; character: CharacterCard; size?: "sm" | "md" }): JSX.Element {
  const layers = () => layersOf(props.studio, props.character, usualFace(props.character));
  return (
    <View class={`items-center justify-center overflow-hidden rounded-full border-2 bg-muted ${props.size === "sm" ? "size-8" : "size-10"}`} style={{ borderColor: props.character.theme_color }}>
      <If when={layers().length > 0} else={<Text class="text-body font-semibold text-muted-foreground">{[...props.character.name][0] ?? "?"}</Text>}>
        <Picture layers={layers()} icon="person" face class={`absolute -top-1 ${props.size === "sm" ? "-left-4 h-24 w-15" : "-left-5 h-30 w-20"}`} />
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
