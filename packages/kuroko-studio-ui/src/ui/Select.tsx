import { type JSX, Text, View } from "nsh";
import { Combobox as BaseCombobox, Select as Base } from "nsh/base";

import { t } from "../words";
import { focusing } from "./focus";
import { Icon } from "./Icon";
import { FIELD, POPUP, POPUP_ROW } from "./surface";

export interface Option {
  value: string;
  title: string;
  group?: string;
}

export interface SelectProps {
  label: string;
  options: readonly Option[];
  value: string | null;
  /** What it says with nothing chosen. */
  placeholder?: string;
  /** Lets the user look for one. */
  searchable?: boolean;
  /** `field`: in a form. `plain`: among text and in toolbars. */
  variant?: "field" | "plain";
  /** Lets the user take the choice back. */
  clearable?: boolean;
  disabled?: boolean;
  class?: string;
  onChange: (value: string | null) => void;
}

const LIST = "max-h-80";
const EMPTY = "px-2 py-1.5 text-note text-faint";
const SEARCH = "h-9 border-b border-border px-2.5 text-body text-foreground placeholder:text-faint outline-none";
const GROUP = "px-2 pt-2 pb-1 text-note font-medium text-faint";

/** One of a list. */
export function Select(props: SelectProps) {
  const title = () => props.options.find((option) => option.value === props.value)?.title ?? props.value;
  const plain = () => props.variant === "plain";
  return (
    <Base
      accessibilityLabel={props.label}
      items={props.options as Option[]}
      value={props.value}
      searchable={props.searchable}
      searchPlaceholder={t("Find")}
      cleanable={props.clearable}
      disabled={props.disabled}
      offset={4}
      cover={false}
      onChange={({ value }) => value !== props.value && props.onChange(value)}
      {...POPUP}
      popupClass={`min-w-44 ${POPUP.popupClass}`}
      listClass={LIST}
      groupClass={GROUP}
      searchClass={SEARCH}
      itemClass={POPUP_ROW}
      empty={<Text class={EMPTY}>{t("Nothing matches")}</Text>}
      renderItem={(item) => (
        <View class="h-8 flex-1 flex-row items-center gap-2">
          <Text class="truncate flex-1 text-body text-popover-foreground">{item.title}</Text>
          <View class="opacity-0 group-selected:opacity-100">
            <Icon name="check" size="sm" class="tint-accent" />
          </View>
        </View>
      )}
      class={props.class}
      trigger={
        // This is what takes the keyboard, and not the view around it.
        <View
          ref={focusing()}
          class={`h-9 flex-row items-center gap-1.5 focus-visible:outline-2 focus-visible:outline-ring ${plain() ? "rounded-(--radius-control) px-2 hover:bg-hover active:bg-press" : `px-2.5 hover:bg-muted ${FIELD}`}`}
        >
          <Text class={`truncate flex-1 text-body ${props.value === null ? "text-faint" : "text-foreground"}`}>
            {title() ?? props.placeholder ?? t("Choose")}
          </Text>
          <Icon name="chevronDown" size="sm" class="tint-faint" />
        </View>
      }
    />
  );
}

export interface SuggestProps {
  label: string;
  options: readonly Option[];
  value: string;
  placeholder?: string;
  class?: string;
  /** What stands before the name of an option: a picture of it. */
  lead?: (option: Option) => JSX.Element;
  /** What can be done with an option without choosing it. */
  trail?: (option: Option) => JSX.Element;
  /** Hears what is typed before it is taken. */
  onType?: (words: string) => void;
  onChange: (value: string) => void;
}

/** One of a list, or whatever else is typed. */
export function Suggest(props: SuggestProps) {
  let typed = "";
  const options = () => {
    const known = props.options as Option[];
    return known.some((option) => option.value === props.value) || props.value === ""
      ? known
      : [{ value: props.value, title: props.value }, ...known];
  };
  const take = (value: string | undefined) => {
    if (value !== undefined && value !== "" && value !== props.value) props.onChange(value);
  };
  return (
    <BaseCombobox
      ref={focusing()}
      accessibilityLabel={props.label}
      items={options()}
      value={props.value === "" ? [] : [props.value]}
      placeholder={props.placeholder}
      offset={4}
      onQueryChange={({ query }) => {
        typed = query;
        if (query.trim() !== "") props.onType?.(query.trim());
      }}
      onChange={({ value }) => {
        typed = "";
        take(value[0]);
      }}
      onClose={() => {
        // Closed with words that name nothing in the list: they are the value.
        const words = typed.trim();
        typed = "";
        if (words !== "" && !options().some((option) => option.title === words)) take(words);
      }}
      {...POPUP}
      popupClass={`min-w-44 ${POPUP.popupClass}`}
      listClass={LIST}
      groupClass={GROUP}
      itemClass={POPUP_ROW}
      empty={<Text class={EMPTY}>{t("Enter takes what you typed")}</Text>}
      class={`h-9 flex-row items-center gap-1.5 px-2.5 focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/25 ${FIELD} ${props.class ?? ""}`}
      inputClass="flex-1 self-stretch bg-transparent text-body text-foreground placeholder:text-faint outline-none"
      triggerButton={<Icon name="chevronDown" size="sm" class="tint-faint" />}
      renderItem={(item) => (
        <View class={`min-w-0 flex-1 flex-row items-center gap-2 ${props.lead || props.trail ? "h-8" : ""}`}>
          {props.lead?.(item as Option)}
          <Text class="truncate flex-1 text-body text-popover-foreground">{item.title}</Text>
          {props.trail?.(item as Option)}
        </View>
      )}
    />
  );
}
