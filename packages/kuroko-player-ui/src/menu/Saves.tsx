import { locale, Scroll, signal, Text, untracked, View } from "nsh";
import { Button } from "nsh/base";
import { t } from "nsh/i18n";

import { CAN_SAVE } from "../files";
import { AUTO_SLOTS, PAGE_SLOTS, PAGES, type Player, QUICK_SLOT } from "../player";
import type { SaveInfo, StageSnapshot } from "../runtime/protocol";
import { StageRenderer } from "../stage/StageRenderer";
import { motion } from "../theme";
import { Button as TextButton, FrameContext, Icon, IconButton, type IconName, Presence, PRESSABLE, Tabs, useControl } from "../ui";

/** The page of what the game saved by itself. */
const AUTO = "auto";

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
  /** The player saved in it: it takes a note, and can be locked. */
  own: boolean;
}

/** What a slot says of its save: the player's own words, or else the line it was made at. */
const about = ({ note, summary }: SaveInfo) => note || summary;

function Slot(props: SlotProps) {
  const { player } = props;
  const save = () => player.saves().get(props.slot);
  const locked = () => save()?.locked ?? false;
  const height = () => (props.width * 9) / 16;
  const spoken = ({ scene_title, timestamp_ms, note }: SaveInfo) =>
    [`${props.name}: ${scene_title}`, note, when(timestamp_ms), locked() ? t("saves.locked") : ""].filter(Boolean).join(", ");
  const chosen = () => {
    if (props.mode === "load") player.askLoad(props.slot);
    else if (save() === undefined || locked()) void player.save(props.slot);
    else {
      player.ask({
        title: t("saves.overwriteTitle", { slot: props.name }),
        message: t("saves.overwriteMessage"),
        action: t("saves.overwrite"),
        run: () => void player.save(props.slot),
      });
    }
  };
  const label = () => (save() ? spoken(save()!) : t("saves.none", { slot: props.name }));
  const empty = () => props.mode === "load" && save() === undefined;
  const { moved, press, ring } = useControl(chosen, { label, enabled: () => !empty() });
  return (
    <View style={{ width: props.width }}>
      <Button
        {...moved}
        disabled={empty()}
        accessibilityLabel={label()}
        onPress={press}
        testID={`slot-${props.slot}`}
        class={`overflow-hidden rounded-(--radius) border border-border bg-card hover:border-primary ${PRESSABLE} ${ring()}`}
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
                <View class="flex-row items-center gap-1">
                  <If when={info().note}>
                    <Icon name="note" size={12} class="tint-muted-foreground" />
                  </If>
                  <Text class="flex-1 truncate text-xs text-muted-foreground">{about(info())}</Text>
                </View>
                <Text class="text-xs text-muted-foreground tabular-nums">{`${props.name} · ${when(info().timestamp_ms)}`}</Text>
              </>
            )}
          </If>
        </View>
      </Button>
      <If when={save()}>
        <View class="absolute end-1 top-1 flex-row rounded-(--radius) bg-card/85">
          <If when={props.own}>
            <IconButton icon="note" label={t("saves.noteLabel", { slot: props.name })} onPress={() => player.askNote(props.slot, props.name)} />
            <IconButton
              icon={locked() ? "lock" : "unlock"}
              label={t("saves.lockLabel", { slot: props.name })}
              on={locked()}
              onPress={() => void player.markSave(props.slot, { locked: !locked() })}
            />
          </If>
          <IconButton
            icon="delete"
            label={t("saves.deleteLabel", { slot: props.name })}
            variant="danger"
            disabled={locked()}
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
const lastPage = signal<string | null>(null);

/** The page with the newest save, for who comes to load. */
function newestPage(player: Player): string {
  const newest = player.newestSave;
  if (newest === null || newest.slot === QUICK_SLOT) return "1";
  return AUTO_SLOTS.includes(newest.slot) ? AUTO : String(Math.ceil(Number(newest.slot) / PAGE_SLOTS));
}

/** What takes the saves to another device and back. A narrow window has only the icon. */
function Move(props: { icon: IconName; label: string; disabled?: boolean; onPress: () => void }) {
  const frame = FrameContext();
  return (
    <If
      when={!frame().compact}
      else={<IconButton icon={props.icon} label={props.label} disabled={props.disabled} onPress={props.onPress} />}
    >
      <TextButton variant="ghost" size="sm" icon={props.icon} disabled={props.disabled} onPress={props.onPress}>
        {props.label}
      </TextButton>
    </If>
  );
}

interface Place {
  slot: string;
  name: string;
  own: boolean;
}

/** Slots to save into or to load from, each with a picture of its moment. */
export function Saves(props: { player: Player; mode: "save" | "load" }) {
  const { player } = props;
  const frame = FrameContext();
  const width = signal(0);
  const columns = () => (frame().compact ? 2 : 3);
  const slotWidth = () => Math.floor((width() - 16 * (columns() - 1)) / columns());
  const loads = () => props.mode === "load";
  // Only the game writes on its own page.
  const first = untracked(() => (loads() ? newestPage(player) : "1"));
  const page = () => (lastPage() === AUTO && !loads() ? "1" : (lastPage() ?? first));
  const pages = () => {
    const own = Array.from({ length: PAGES }, (_, i) => ({ value: String(i + 1), label: String(i + 1) }));
    return loads() ? [{ value: AUTO, label: t("saves.autoPage") }, ...own] : own;
  };
  const slots = (): Place[] => {
    const before = (Number(page()) - 1) * PAGE_SLOTS;
    const slots = Array.from({ length: PAGE_SLOTS }, (_, i) => before + i + 1);
    return slots.map((n) => ({ slot: String(n), name: t("saves.slot", { number: n }), own: true }));
  };
  /** The newest first. */
  const autosaves = (): Place[] => {
    const saves = AUTO_SLOTS.flatMap((slot) => player.saves().get(slot) ?? []).sort((a, b) => b.timestamp_ms - a.timestamp_ms);
    return saves.map(({ slot }, at) => ({ slot, name: t("saves.auto", { number: at + 1 }), own: false }));
  };
  const quick = (): Place[] => (loads() && page() === "1" && player.saves().has(QUICK_SLOT) ? [{ slot: QUICK_SLOT, name: t("saves.quick"), own: false }] : []);
  const all = () => (page() === AUTO ? autosaves() : [...quick(), ...slots()]);
  return (
    <View class="flex-1 gap-4">
      <View class="flex-row items-center justify-between gap-4">
        <Tabs label={t("saves.pages")} variant="row" items={pages()} value={page()} onChange={lastPage.set} />
        <If when={loads()}>
          <View class="flex-row gap-1">
            <If when={CAN_SAVE}>
              <Move icon="export" label={t("saves.export")} disabled={player.saves().size === 0} onPress={() => void player.exportSaves()} />
            </If>
            <Move icon="import" label={t("saves.import")} onPress={() => void player.importSaves()} />
          </View>
        </If>
      </View>
      <If when={page() === AUTO && all().length === 0}>
        <Text class="py-6 text-base text-muted-foreground">{player.preferences().autosave ? t("saves.autoEmpty") : t("saves.autoOff")}</Text>
      </If>
      <Scroll class="flex-1" contentClass="pb-6">
        <View class="flex-row flex-wrap gap-4" onLayout={({ bounds }) => width.set(bounds.size.width)}>
          <If when={width() > 0}>
            <Each of={all()} key={(item) => item.slot}>
              {(item) => <Slot player={player} slot={item().slot} name={item().name} own={item().own} mode={props.mode} width={slotWidth()} />}
            </Each>
          </If>
        </View>
      </Scroll>
    </View>
  );
}
