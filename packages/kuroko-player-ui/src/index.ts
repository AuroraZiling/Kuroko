// The Kuroko player as a library: Studio and other hosts mount `PlayerView`
// over a `Player`, or its `StageView` and `Story` with controls of their own.

export { Camera } from "./board/camera";
export {
  ARROWS,
  boundsOf,
  type Box,
  type Drawing,
  type Drawn,
  head,
  type Line,
  lineOf,
  type Link,
  linksOf,
  nearest,
  type Point,
  type Shift,
  trace,
  wordsAt,
} from "./board/links";
export { follow } from "./follow";
export { loadFonts } from "./fonts";
export { type Arranging, ArrangeContext, anchorOf, keepsOf, keptAt, rectOf, type Room, type Side, type Spot, spotOf, wholePart } from "./layout";
export { DEVICE_LANGUAGES, rightToLeft, speak } from "./language";
export { TitlePicture, type TitlePictureProps } from "./menu/Title";
export { Player, type PageName, type PlayerOptions, QUICK_SLOT, type Question } from "./player";
export { PlayerView, type PlayerViewProps } from "./PlayerView";
export {
  type CallFunction,
  type CallProps,
  type CallScreen,
  type ChoiceList,
  type ChoiceProps,
  collector,
  type CustomUi,
  type CustomUiApi,
  type DialogueBox,
  type DialogueProps,
  type GameMenu,
  type GlossaryView,
  type HudOverlay,
  type SpeechBubble,
  type ChatScreen,
  type BubbleProps,
  type ChatMessage,
  type ChatProps,
  type MapView,
  type HudProps,
  type MenuProps,
  NO_CUSTOM_UI,
  type Parts,
  STAND_INS,
  type TimeLeft,
  type TitleProps,
  type TitleScreen,
} from "./runtime/custom";
export * from "./runtime/protocol";
export { nativeSound, type Sound, webSound } from "./runtime/sound";
export { type Rect, type StageExtras, StageRenderer, type StageRendererProps, stageRect, type StageState } from "./stage/StageRenderer";
export { Lens } from "./stage/lens";
export { shapeOf } from "./stage/models";
export { ModelView, type ModelViewProps } from "./stage/ModelView";
export { StageView, type StageViewProps } from "./stage/StageView";
export { poseAt, type Pose, rgb, type Rgb } from "./stage/play";
export type { Retouch } from "./story/Dialogue";
export { type Layer, layered, layerKey, Layers, type LayersProps, sizeOf } from "./stage/Layers";
export { FacePicture, type FacePictureProps } from "./story/Face";
export { RichText, type RichTextProps } from "./story/RichText";
export { Story, type StoryProps, storyRect } from "./story/Story";
export { plain } from "./text";
export { contrast, gameTheme, parseColor, type Rgba, textOn } from "./theme";
export { Typewriter } from "./typewriter";
export { type Frame, FrameContext, InterfaceFrame } from "./ui";
export { TRANSLATIONS } from "./words";
