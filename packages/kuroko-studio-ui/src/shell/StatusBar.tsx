import { type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { problemsOf } from "../script/Problems";
import type { Playtest } from "../stage/playtest";
import type { Rehearsal } from "../stage/rehearsal";
import type { ChecksPart, Studio } from "../studio";
import { counted, Icon, IconButton, type IconName, RING, Tooltip } from "../ui";
import { t, tn } from "../words";
import { toggleChecks } from "./diagnosis";
import type { Finding } from "./finding";

/** The foot of the window: what is wrong, where the writer is, and whether it is saved. Nothing else counts these. */
export function StatusBar(props: { studio: Studio; rehearsal: Rehearsal; playtest: Playtest; finding: Finding; onSave: () => void }): JSX.Element {
  const { studio, rehearsal, playtest, finding } = props;
  const problems = () => problemsOf(studio);
  // The worst come first.
  const broken = () => problems()[0]?.severity === "error" || studio.snapshot().broken !== null;
  const missing = () => studio.snapshot().unresolved.length;
  const open = (part: ChecksPart) => studio.checking() && studio.checks() === part;
  const place = () => {
    const beat = rehearsal.beat();
    return beat && [beat.scene, `#${beat.label}`, t("Beat %{number}", { number: beat.number })].join(" · ");
  };
  const conflicts = () => studio.snapshot().conflicts;
  const unsaved = () => studio.snapshot().unsaved.length > 0;
  return (
    <View role="toolbar" accessibilityLabel={t("Status")} class="h-6.5 flex-row items-stretch border-t border-border bg-background px-1.5">
      <Item
        icon={broken() ? "error" : problems().length > 0 ? "warning" : "check"}
        tint={broken() ? "tint-destructive" : problems().length > 0 ? "tint-warning" : "tint-faint"}
        words={counted(problems().length, "problem")}
        hint={t("What is wrong with the game")}
        keys="mod+shift+m"
        pressed={open("problems")}
        onPress={() => toggleChecks(studio, "problems")}
      />
      <If when={missing() > 0}>
        <Item
          icon="image"
          tint="tint-faint"
          words={counted(missing(), "missing asset")}
          hint={t("Pictures and sounds that are still to be made")}
          pressed={open("missing")}
          onPress={() => toggleChecks(studio, "missing")}
        />
      </If>
      <If when={conflicts().length > 0}>
        <Item
          icon="columns"
          tint="tint-warning"
          words={tn(conflicts().length, "%{count} file to decide on", "%{count} files to decide on")}
          hint={t("Another program changed it too. Compare both versions")}
          onPress={() => studio.comparing.show(studio.comparing.waiting()[0] ?? conflicts()[0]!)}
        />
      </If>
      <If when={playtest.state() !== "off"}>
        <View class="flex-row items-center gap-1.5 px-2">
          <Icon name="screen" size="xs" class="tint-faint" />
          <Text class="text-note text-muted-foreground">
            {playtest.state() === "preparing" ? t("The game's window opens…") : t("The game plays in a window of its own")}
          </Text>
        </View>
      </If>
      <If when={finding.going()}>{(going) => <Going finding={finding} {...going()} />}</If>
      <View class="min-w-0 flex-1 flex-row justify-end">
        <If when={place()}>
          {(place) => <Item words={place()} hint={t("Back to this line")} onPress={() => (studio.toScript(), studio.toCaret())} />}
        </If>
      </View>
      <If when={unsaved()} else={<Text class="self-center px-2 text-note text-faint">{t("Saved")}</Text>}>
        <Item dot words={t("Not saved yet")} hint={t("Save everything")} keys="mod+s" onPress={props.onSave} />
      </If>
    </View>
  );
}

/** What was looked for, and which of what was found is open: on to the others, and back to all of them. */
function Going(props: { finding: Finding; query: string; at: number; count: number }): JSX.Element {
  const { finding } = props;
  const which = () => (props.at < 0 ? t("%{count} found", { count: props.count }) : t("%{at} of %{count}", { at: props.at + 1, count: props.count }));
  return (
    <View role="group" accessibilityLabel={t("What was found")} class="min-w-0 shrink flex-row items-center border-l border-border pl-1">
      <Item icon="search" tint="tint-faint" words={`“${props.query}” · ${which()}`} hint={t("Back to all that was found")} keys="mod+k" onPress={() => finding.start()} />
      <IconButton icon="up" size="sm" label={t("The one before of what was found")} keys="shift+f4" placement="top" disabled={!finding.canStep(-1)} onPress={() => finding.step(-1)} />
      <IconButton icon="down" size="sm" label={t("The next of what was found")} keys="f4" placement="top" disabled={!finding.canStep(1)} onPress={() => finding.step(1)} />
      <IconButton icon="close" size="sm" label={t("Look for nothing any more")} placement="top" onPress={() => finding.forget()} />
    </View>
  );
}

interface ItemProps {
  icon?: IconName;
  tint?: string;
  /** Something waits to be saved. */
  dot?: boolean;
  words: string;
  hint: string;
  keys?: string;
  /** For one that opens something: whether it is open. */
  pressed?: boolean;
  onPress: () => void;
}

function Item(props: ItemProps): JSX.Element {
  return (
    <Base
      accessibilityLabel={props.words}
      accessibilityHint={props.hint}
      accessibilityState={props.pressed === undefined ? undefined : { expanded: props.pressed }}
      onPress={props.onPress}
      class={`min-w-0 flex-row items-center gap-1.5 px-2 transition-colors duration-120 ${props.pressed ? "bg-selected" : "hover:bg-hover active:bg-press"} ${RING}`}
    >
      <If when={props.pressed}>
        <View class="absolute inset-x-0 top-0 h-0.5 bg-accent" />
      </If>
      <If when={props.icon}>{(icon) => <Icon name={icon()} size="xs" class={props.tint} />}</If>
      <If when={props.dot}>
        <View class="size-1.5 rounded-full bg-accent" />
      </If>
      <Text class={`truncate text-note tabular-nums ${props.pressed ? "text-foreground" : "text-muted-foreground"}`}>{props.words}</Text>
      <Tooltip label={props.hint} keys={props.keys} placement="top" />
    </Base>
  );
}
