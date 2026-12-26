import { Image } from "nsh";

import arrangeIcon from "./icons/arrange.svg";
import boardIcon from "./icons/board.svg";
import bookIcon from "./icons/book.svg";
import branchIcon from "./icons/branch.svg";
import cameraIcon from "./icons/camera.svg";
import chartIcon from "./icons/chart.svg";
import checkIcon from "./icons/check.svg";
import chevronDownIcon from "./icons/chevron-down.svg";
import chevronLeftIcon from "./icons/chevron-left.svg";
import chevronRightIcon from "./icons/chevron-right.svg";
import choiceIcon from "./icons/choice.svg";
import clockIcon from "./icons/clock.svg";
import closeIcon from "./icons/close.svg";
import columnsIcon from "./icons/columns.svg";
import commentIcon from "./icons/comment.svg";
import downIcon from "./icons/down.svg";
import effectIcon from "./icons/effect.svg";
import enterIcon from "./icons/enter.svg";
import errorIcon from "./icons/error.svg";
import expandIcon from "./icons/expand.svg";
import exportIcon from "./icons/export.svg";
import eyeIcon from "./icons/eye.svg";
import filmIcon from "./icons/film.svg";
import filterIcon from "./icons/filter.svg";
import fitIcon from "./icons/fit.svg";
import flagIcon from "./icons/flag.svg";
import folderIcon from "./icons/folder.svg";
import frameIcon from "./icons/frame.svg";
import globeIcon from "./icons/globe.svg";
import gripIcon from "./icons/grip.svg";
import homeIcon from "./icons/home.svg";
import imageIcon from "./icons/image.svg";
import infoIcon from "./icons/info.svg";
import jumpIcon from "./icons/jump.svg";
import labelIcon from "./icons/label.svg";
import languagesIcon from "./icons/languages.svg";
import layersIcon from "./icons/layers.svg";
import leaveIcon from "./icons/leave.svg";
import locateIcon from "./icons/locate.svg";
import magnetIcon from "./icons/magnet.svg";
import menuIcon from "./icons/menu.svg";
import micIcon from "./icons/mic.svg";
import minusIcon from "./icons/minus.svg";
import moonIcon from "./icons/moon.svg";
import moreIcon from "./icons/more.svg";
import moveIcon from "./icons/move.svg";
import musicIcon from "./icons/music.svg";
import muteIcon from "./icons/mute.svg";
import nextIcon from "./icons/next.svg";
import paletteIcon from "./icons/palette.svg";
import panelIcon from "./icons/panel.svg";
import panelLeftIcon from "./icons/panel-left.svg";
import panelRightIcon from "./icons/panel-right.svg";
import paragraphIcon from "./icons/paragraph.svg";
import pauseIcon from "./icons/pause.svg";
import personIcon from "./icons/person.svg";
import pinIcon from "./icons/pin.svg";
import playIcon from "./icons/play.svg";
import playheadIcon from "./icons/playhead.svg";
import plusIcon from "./icons/plus.svg";
import previousIcon from "./icons/previous.svg";
import repeatIcon from "./icons/repeat.svg";
import restartIcon from "./icons/restart.svg";
import saveIcon from "./icons/save.svg";
import sceneIcon from "./icons/scene.svg";
import screenIcon from "./icons/screen.svg";
import searchIcon from "./icons/search.svg";
import shrinkIcon from "./icons/shrink.svg";
import soundIcon from "./icons/sound.svg";
import speechIcon from "./icons/speech.svg";
import stopIcon from "./icons/stop.svg";
import sunIcon from "./icons/sun.svg";
import trashIcon from "./icons/trash.svg";
import upIcon from "./icons/up.svg";
import variableIcon from "./icons/variable.svg";
import warningIcon from "./icons/warning.svg";

const ICONS = {
  arrange: arrangeIcon,
  board: boardIcon,
  book: bookIcon,
  branch: branchIcon,
  camera: cameraIcon,
  chart: chartIcon,
  check: checkIcon,
  chevronDown: chevronDownIcon,
  chevronLeft: chevronLeftIcon,
  chevronRight: chevronRightIcon,
  choice: choiceIcon,
  clock: clockIcon,
  close: closeIcon,
  columns: columnsIcon,
  comment: commentIcon,
  down: downIcon,
  effect: effectIcon,
  enter: enterIcon,
  error: errorIcon,
  expand: expandIcon,
  export: exportIcon,
  eye: eyeIcon,
  film: filmIcon,
  filter: filterIcon,
  fit: fitIcon,
  flag: flagIcon,
  folder: folderIcon,
  frame: frameIcon,
  globe: globeIcon,
  grip: gripIcon,
  home: homeIcon,
  image: imageIcon,
  info: infoIcon,
  jump: jumpIcon,
  label: labelIcon,
  languages: languagesIcon,
  layers: layersIcon,
  leave: leaveIcon,
  locate: locateIcon,
  magnet: magnetIcon,
  menu: menuIcon,
  mic: micIcon,
  minus: minusIcon,
  moon: moonIcon,
  more: moreIcon,
  move: moveIcon,
  music: musicIcon,
  mute: muteIcon,
  next: nextIcon,
  palette: paletteIcon,
  panel: panelIcon,
  panelLeft: panelLeftIcon,
  panelRight: panelRightIcon,
  paragraph: paragraphIcon,
  pause: pauseIcon,
  person: personIcon,
  pin: pinIcon,
  play: playIcon,
  playhead: playheadIcon,
  plus: plusIcon,
  previous: previousIcon,
  repeat: repeatIcon,
  restart: restartIcon,
  save: saveIcon,
  scene: sceneIcon,
  screen: screenIcon,
  search: searchIcon,
  shrink: shrinkIcon,
  sound: soundIcon,
  speech: speechIcon,
  stop: stopIcon,
  sun: sunIcon,
  trash: trashIcon,
  up: upIcon,
  variable: variableIcon,
  warning: warningIcon,
} as const;

export type IconName = keyof typeof ICONS;

export interface IconProps {
  name: IconName;
  size?: "xs" | "sm" | "md" | "lg";
  /** Its color, as a `tint-*` class. */
  class?: string;
}

const SIZES = { xs: "size-3.5", sm: "size-4", md: "size-4.5", lg: "size-7" } as const;

/** A drawing of the one icon family. It never speaks: the control around it has the name. */
export function Icon(props: IconProps) {
  return (
    <Image
      src={ICONS[props.name]}
      accessibilityElementsHidden
      class={`${SIZES[props.size ?? "md"]} shrink-0 object-contain ${props.class ?? "tint-muted-foreground"}`}
    />
  );
}
