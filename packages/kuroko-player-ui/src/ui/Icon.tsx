import { Image } from "nsh";

import auto from "./icons/auto.svg";
import back from "./icons/back.svg";
import backlog from "./icons/backlog.svg";
import close from "./icons/close.svg";
import trash from "./icons/delete.svg";
import gallery from "./icons/gallery.svg";
import hide from "./icons/hide.svg";
import home from "./icons/home.svg";
import load from "./icons/load.svg";
import lock from "./icons/lock.svg";
import more from "./icons/more.svg";
import quickLoad from "./icons/quick-load.svg";
import quickSave from "./icons/quick-save.svg";
import rewind from "./icons/rewind.svg";
import save from "./icons/save.svg";
import settings from "./icons/settings.svg";
import skip from "./icons/skip.svg";
import voice from "./icons/voice.svg";

const ICONS = {
  auto, back, backlog, close, delete: trash, gallery, hide, home, load, lock, more, quickLoad, quickSave, rewind, save,
  settings, skip, voice,
} as const;

export type IconName = keyof typeof ICONS;

export interface IconProps {
  name: IconName;
  size?: "sm" | "md" | "lg";
  /** Its color, as a `tint-*` class. */
  class?: string;
}

const SIZES = { sm: "size-4", md: "size-5", lg: "size-6" } as const;

/** A drawing of the one icon family. It never speaks: the control around it has the name. */
export function Icon(props: IconProps) {
  return (
    <Image
      src={ICONS[props.name]}
      accessibilityElementsHidden
      class={`${SIZES[props.size ?? "md"]} object-contain ${props.class ?? "tint-foreground"}`}
    />
  );
}
