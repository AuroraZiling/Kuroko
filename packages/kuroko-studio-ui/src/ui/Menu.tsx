import { type JSX, keymap, Text, View } from "nsh";
import { ContextMenu as BaseContextMenu, Menu as BaseMenu, MenuItem, MenuSeparator } from "nsh/base";

import { Icon, type IconName } from "./Icon";
import { POPUP, POPUP_ROW } from "./surface";

/** A command of a menu; `null` is a line between two groups. */
export interface Command {
  label: string;
  icon?: IconName;
  keys?: string;
  /** Takes something away. */
  danger?: boolean;
  /** For one of a few: whether it is the one. */
  checked?: boolean;
  disabled?: boolean;
  run: () => void;
}

export type Commands = readonly (Command | null)[];

function Rows(props: { commands: Commands }) {
  return (
    <Each of={props.commands as (Command | null)[]} key={(command, index) => command?.label ?? index}>
      {(command) => (
        <If when={command()} else={<MenuSeparator class="mx-1 my-1 h-px bg-border" />}>
          {(shown) => (
            <MenuItem disabled={shown().disabled} checked={shown().checked} onSelect={() => shown().run()} class={POPUP_ROW}>
              <View class="w-4 items-center">
                <If when={shown().checked ? "check" : shown().icon}>
                  {(icon) => (
                    <Icon
                      name={icon()}
                      size="sm"
                      class={shown().danger ? "tint-destructive" : shown().checked ? "tint-accent" : "tint-muted-foreground"}
                    />
                  )}
                </If>
              </View>
              <Text class={`flex-1 text-body ${shown().danger ? "text-destructive" : "text-popover-foreground"}`}>
                {shown().label}
              </Text>
              <If when={shown().keys}>{(keys) => <Text class="pl-4 text-note text-faint">{keymap.label(keys())}</Text>}</If>
            </MenuItem>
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
