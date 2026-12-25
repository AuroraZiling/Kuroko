import { type JSX, signal, Text, View } from "nsh";
import { type ModelSnapshot, ModelView } from "kuroko-player-ui";

import { layersOf } from "../library/faces";
import { FileDrop } from "../library/Files";
import { spaced } from "../library/items";
import { Lift } from "../library/Lift";
import { Stack } from "../library/Stack";
import type { Described } from "../native/types";
import { Names } from "../stage/Person";
import { Button, Icon, IconButton, MoreButton } from "../ui";
import { t } from "../words";
import type { Drawing } from "./drawing";

/**
 * Somebody from head to foot, as they are looked at: with the chosen expression, in what they wear. It stays while the
 * page beside it moves. A picture dropped on it is the one of that expression in that outfit.
 */
export function Figure(props: { drawing: Drawing }): JSX.Element {
  const { drawing } = props;
  const { studio, character, looking } = drawing;
  const { face, dress, wear, stand } = looking;
  const layers = () => layersOf(studio, character(), face(), dress());
  const drawn = () => layers().length > 0;
  /** They are a model that this Studio can show. */
  const moves = () => studio.ask<Described | null>((project) => project.model(character().id))?.has != null;
  /** What their model does, if it is here to be seen. */
  const played = () => {
    if (!moves()) return null;
    const { outfit, pose } = dress();
    return studio.ask<ModelSnapshot | null>((project) => project.modelState(character().id, face(), outfit ?? null, pose ?? null));
  };
  const talks = signal(false);
  const framed = () => drawn() || moves();
  const label = () => `${character().name}, ${face()}`;
  return (
    <View class="min-h-0 flex-1 gap-3" testID="figure">
      <FileDrop
        class={`min-h-40 flex-1 overflow-hidden rounded-(--radius-card) border @min-[540px]:max-h-120 ${framed() ? "bg-muted" : "border-dashed"}`}
        over="border-accent bg-chosen"
        idle={framed() ? "border-border" : "border-input"}
        onFiles={(files) => drawing.take(face(), files)}
      >
        <Lift studio={studio} item={drawing.item(face())} class="flex-1 cursor-grab">
          <If when={played()}>
            {(model) => <ModelView model={model()} file={(file) => studio.url(file)} talking={talks()} accessibilityLabel={label()} />}
          </If>
          <If
            when={framed()}
            else={
              <View class="flex-1 items-center justify-center gap-3 p-6">
                <Icon name="person" size="lg" class="tint-faint" />
                <Text class="line-clamp-6 text-center text-body text-pretty text-muted-foreground">
                  {character().sprites[face()]?.description ?? t("Still to be drawn")}
                </Text>
                <Text class="text-center text-note text-faint">{t("Drop its picture here")}</Text>
              </View>
            }
          >
            <If when={!moves()}>
              <View accessibilityLabel={label()} role="image" class="flex-1">
                <Stack layers={layers()} fit="contain" at="bottom" />
              </View>
            </If>
          </If>
        </Lift>
      </FileDrop>
      <View class="flex-row items-center gap-1.5">
        <Text class="min-w-0 flex-1 truncate px-1 text-body font-semibold text-foreground">{spaced(face())}</Text>
        <If
          when={moves()}
          else={<Button size="sm" icon="image" onPress={() => void drawing.pick(face())}>{drawn() ? t("Replace…") : t("Import…")}</Button>}
        >
          <IconButton icon="speech" label={t("Let them talk")} pressed={talks()} onPress={() => talks.update((on) => !on)} />
        </If>
        <MoreButton label={t("What to do with %{face}", { face: face() })} commands={drawing.commands(face())} />
      </View>
      <Names label={t("Outfit")} names={character().outfits ?? []} value={dress().outfit ?? undefined} onChange={wear} />
      <Names label={t("Pose")} names={character().poses ?? []} value={dress().pose ?? undefined} onChange={stand} />
    </View>
  );
}
