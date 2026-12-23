import { locale, Scroll, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { t } from "nsh/i18n";

import { type Player, QUICK_SLOT } from "../player";
import type { SaveInfo, StageSnapshot } from "../runtime/protocol";
import { StageRenderer } from "../stage/StageRenderer";
import { motion } from "../theme";
import { FrameContext, IconButton, Presence, PRESSABLE, Tabs } from "../ui";

const PAGES = 8;
const SLOTS = 6;

/** The stage of a save, unless an older engine wrote it in another form. */
export function stageOf(save: SaveInfo): StageSnapshot | null {
  const stage = save.stage as Partial<StageSnapshot> | null;
  const whole = typeof stage === "object" && stage !== null && Array.isArray(stage.characters) && Array.isArray(stage.effects) && stage.camera !== undefined && typeof stage.width === "number";
  return whole ? (stage as StageSnapshot) : null;
}

/** Day and time, short. */
export function when(timestamp: number): string {
  return new Intl.DateTimeFormat(locale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(timestamp));
}

interface SlotProps {
  player: Player;
  slot: string;
  name: string;
  mode: "save" | "load";
  width: number;
}

function Slot(props: SlotProps) {
  const { player } = props;
  const save = () => player.saves().get(props.slot);
  const height = () => (props.width * 9) / 16;
  const press = () => {
    if (props.mode === "load") player.askLoad(props.slot);
    else if (save() === undefined) void player.save(props.slot);
    else {
      player.ask({
        title: t("saves.overwriteTitle", { slot: props.name }),
        message: t("saves.overwriteMessage"),
        action: t("saves.overwrite"),
        run: () => void player.save(props.slot),
      });
    }
  };
  return (
    <View style={{ width: props.width }}>
      <Button
        disabled={props.mode === "load" && save() === undefined}
        accessibilityLabel={save() ? `${props.name}: ${save()!.scene_title}, ${when(save()!.timestamp_ms)}` : t("saves.none", { slot: props.name })}
        onPress={press}
        testID={`slot-${props.slot}`}
        class={`overflow-hidden rounded-(--radius) border border-border bg-card hover:border-primary ${PRESSABLE}`}
      >
        <View class="overflow-hidden bg-muted" style={{ height: height() }}>
          <If
            when={save()}
            else={
              <View class="flex-1 items-center justify-center">
                <Text class="text-sm text-muted-foreground">{props.mode === "save" ? t("saves.here") : t("saves.empty")}</Text>
              </View>
            }
          >
            {(info) => (
              <If when={stageOf(info())}>
                {(stage) => (
                  <Presence when duration={motion.slow} class="flex-1">
                    <StageRenderer
                      state={{ snapshot: stage(), cues: [], instant: true }}
                      url={player.url}
                      width={props.width - 2}
                      height={height()}
                      programs={player.game().effects}
                      paused
                    />
                  </Presence>
                )}
              </If>
            )}
          </If>
        </View>
        <View class="h-18 justify-center gap-0.5 px-3">
          <Text class="truncate text-sm font-medium text-card-foreground">{save()?.scene_title ?? props.name}</Text>
          <If when={save()}>
            {(info) => (
              <>
                <Text class="truncate text-xs text-muted-foreground">{info().summary}</Text>
                <Text class="text-xs text-muted-foreground tabular-nums">{`${props.name} · ${when(info().timestamp_ms)}`}</Text>
              </>
            )}
          </If>
        </View>
      </Button>
      <If when={save()}>
        <View class="absolute right-1 top-1 rounded-(--radius) bg-card/85">
          <IconButton
            icon="delete"
            label={t("saves.deleteLabel", { slot: props.name })}
            variant="danger"
            onPress={() =>
              player.ask({
                title: t("saves.deleteTitle", { slot: props.name }),
                message: t("saves.deleteMessage"),
                action: t("saves.delete"),
                danger: true,
                run: () => void player.deleteSave(props.slot),
              })
            }
          />
        </View>
      </If>
    </View>
  );
}

// The page of slots the player looked at last.
const lastPage = signal("1");

/** Slots to save into or to load from, each with a picture of its moment. */
export function Saves(props: { player: Player; mode: "save" | "load" }) {
  const frame = FrameContext();
  const width = signal(0);
  const columns = () => (frame().compact ? 2 : 3);
  const slotWidth = () => Math.floor((width() - 16 * (columns() - 1)) / columns());
  const slots = () => {
    const page = Number(lastPage()) - 1;
    const slots = Array.from({ length: SLOTS }, (_, i) => page * SLOTS + i + 1);
    return slots.map((n) => ({ slot: String(n), name: t("saves.slot", { number: n }) }));
  };
  const quick = () => props.mode === "load" && lastPage() === "1" && props.player.saves().has(QUICK_SLOT);
  const all = () => (quick() ? [{ slot: QUICK_SLOT, name: t("saves.quick") }, ...slots()] : slots());
  return (
    <View class="flex-1 gap-4">
      <Tabs
        label={t("saves.pages")}
        variant="row"
        items={Array.from({ length: PAGES }, (_, i) => ({ value: String(i + 1), label: String(i + 1) }))}
        value={lastPage()}
        onChange={lastPage.set}
      />
      <Scroll class="flex-1" contentClass="pb-6">
        <View class="flex-row flex-wrap gap-4" onLayout={({ bounds }) => width.set(bounds.size.width)}>
          <If when={width() > 0}>
            <Each of={all()} key={(item) => item.slot}>
              {(item) => <Slot player={props.player} slot={item().slot} name={item().name} mode={props.mode} width={slotWidth()} />}
            </Each>
          </If>
        </View>
      </Scroll>
    </View>
  );
}
