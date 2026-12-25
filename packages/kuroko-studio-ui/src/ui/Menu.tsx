import { type JSX, keymap, Text, View } from "nsh";
import { ContextMenu as BaseContextMenu, Menu as BaseMenu, MenuItem, MenuSeparator, Submenu } from "nsh/base";

import { Icon, type IconName } from "./Icon";
import { POPUP, POPUP_ROW, RING } from "./surface";

/** A command of a menu; `null` is a line between two groups. */
export interface Command {
  label: string;
  /** What it is called to who does not see the caption above it. */
  says?: string;
  /** What it does, in a line below its name, where that does not say it. */
  about?: string;
  icon?: IconName;
  keys?: string;
  /** Takes something away. */
  danger?: boolean;
  /** For one of a few: whether it is the one. */
  checked?: boolean;
  disabled?: boolean;
  /** What it opens beside it, in place of doing something. */
  commands?: Commands;
  run?: () => void;
}

/** The name of the commands below it, and what they have in common. */
export interface Caption {
  caption: string;
  about?: string;
}

export type Commands = readonly (Command | Caption | null)[];

/** A row that says more than its name. */
const TALL_ROW = POPUP_ROW.replace("h-8", "py-1.5");

/** What a row of a menu shows. */
function Row(props: { command: Command }) {
  return (
    <>
      <View class="w-4 items-center">
        <If when={props.command.checked ? "check" : props.command.icon}>
          {(icon) => (
            <Icon
              name={icon()}
              size="sm"
              class={props.command.danger ? "tint-destructive" : props.command.checked ? "tint-accent" : "tint-muted-foreground"}
            />
          )}
        </If>
      </View>
      <View class="min-w-0 flex-1">
        <Text class={`text-body ${props.command.danger ? "text-destructive" : "text-popover-foreground"}`}>{props.command.label}</Text>
        <If when={props.command.about}>{(about) => <Text class="truncate text-note text-faint">{about()}</Text>}</If>
      </View>
      <If when={props.command.keys}>{(keys) => <Text class="pl-4 text-note text-faint">{keymap.label(keys())}</Text>}</If>
    </>
  );
}

function Heads(props: { caption: Caption }): JSX.Element {
  return (
    <View class="max-w-80 px-2 pt-1.5 pb-1">
      <Text class="text-note font-medium text-muted-foreground">{props.caption.caption}</Text>
      <If when={props.caption.about}>{(about) => <Text class="text-note text-pretty text-faint">{about()}</Text>}</If>
    </View>
  );
}

function Rows(props: { commands: Commands }): JSX.Element {
  return (
    <Each of={props.commands as (Command | Caption | null)[]} key={(row, index) => (row === null ? index : "caption" in row ? row.caption : (row.says ?? row.label))}>
      {(row) => (
        <If when={row()} else={<MenuSeparator class="mx-1 my-1 h-px bg-border" />}>
          {(some) => (
            <If when={"caption" in some() ? null : (some() as Command)} else={<Heads caption={some() as Caption} />}>
              {(shown) => (
                <If
                  when={shown().commands}
                  else={
                    <MenuItem
                      accessibilityLabel={[shown().says ?? shown().label, shown().about].filter(Boolean).join(". ")}
                      disabled={shown().disabled}
                      checked={shown().checked}
                      onSelect={() => shown().run?.()}
                      class={shown().about === undefined ? POPUP_ROW : TALL_ROW}
                    >
                      <Row command={shown()} />
                    </MenuItem>
                  }
                >
                  {(more) => (
                    <Submenu
                      disabled={shown().disabled}
                      trigger={
                        <View class={POPUP_ROW}>
                          <Row command={shown()} />
                          <Icon name="chevronRight" size="sm" class="tint-faint" />
                        </View>
                      }
                    >
                      <Rows commands={more()} />
                    </Submenu>
                  )}
                </If>
              )}
            </If>
          )}
        </If>
      )}
    </Each>
  );
}

export interface MenuProps {
  commands: Commands;
  align?: "start" | "end";
  /** What opens it. */
  trigger: JSX.Element;
}

/** Commands under a button. */
export function Menu(props: MenuProps) {
  return (
    <BaseMenu
      offset={4}
      align={props.align ?? "start"}
      {...POPUP}
      popupClass={`min-w-52 ${POPUP.popupClass}`}
      trigger={props.trigger}
    >
      <Rows commands={props.commands} />
    </BaseMenu>
  );
}

/** The button with three dots, which opens the commands of one thing. */
export function MoreButton(props: { label: string; commands: Commands }) {
  return (
    <Menu
      align="end"
      commands={props.commands}
      trigger={
        <View
          accessibilityLabel={props.label}
          class={`size-8 items-center justify-center rounded-(--radius-control) hover:bg-hover active:bg-press ${RING}`}
        >
          <Icon name="more" />
        </View>
      }
    />
  );
}

export interface ContextMenuProps {
  commands: Commands;
  class?: string;
  children: JSX.Element;
}

/** The commands of what is under the pointer. */
export function ContextMenu(props: ContextMenuProps) {
  return (
    <BaseContextMenu
      disabled={props.commands.length === 0}
      class={props.class}
      {...POPUP}
      popupClass={`min-w-48 ${POPUP.popupClass}`}
      trigger={props.children}
    >
      <Rows commands={props.commands} />
    </BaseContextMenu>
  );
}
