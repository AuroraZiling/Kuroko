import { Image } from "nsh";

// The drawings are here and not in files: Studio shows parts of this interface, and an app ships only the files of its
// own folder. Each is on a 24 by 24 grid, in strokes of 2.
const DRAWINGS = {
  auto: '<path d="M8 5.5v13l10.5-6.5z"/>',
  back: '<path d="M20 12H4"/><path d="m10 6-6 6 6 6"/>',
  backlog: '<path d="M4 6h16"/><path d="M4 12h16"/><path d="M4 18h10"/>',
  circle: '<circle cx="12" cy="12" r="8"/>',
  close: '<path d="M6 6l12 12"/><path d="M18 6 6 18"/>',
  delete: '<path d="M4 7h16"/><path d="M9 7V4h6v3"/><path d="m6 7 1 13h10l1-13"/><path d="M10 11v5"/><path d="M14 11v5"/>',
  end: '<path d="M10 4H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h4"/><path d="M9 12h11"/><path d="m16 8 4 4-4 4"/>',
  ending: '<path d="M6 21V4"/><path d="M6 4.500h12l-2.500 4 2.500 4H6"/>',
  export: '<path d="M14 4H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h8"/><path d="M10 12h11"/><path d="m17 8 4 4-4 4"/>',
  gallery: '<rect x="3" y="5" width="18" height="14" rx="2"/><circle cx="8.500" cy="10" r="1.500"/><path d="m21 16-5-5-8 8"/>',
  glossary: '<path d="M5 5.500A2.500 2.500 0 0 1 7.500 3H19v18H7.500A2.500 2.500 0 0 1 5 18.500z"/><path d="M5 18.500A2.500 2.500 0 0 1 7.500 16H19"/><path d="M9.500 7.500h5.500"/>',
  farther: '<path d="M5 12h14"/>',
  hide: '<path d="M4 4l16 16"/><path d="M10 5.3A9.6 9.6 0 0 1 12 5c5 0 8.5 4 9.5 7a12 12 0 0 1-2.6 4"/><path d="M6.4 6.9A12 12 0 0 0 2.5 12c1 3 4.5 7 9.500 7a9.500 9.500 0 0 0 4.800-1.300"/><path d="M9.900 9.900a3 3 0 0 0 4.200 4.200"/>',
  home: '<path d="m4 11 8-7 8 7"/><path d="M6 9.500V20h12V9.500"/><path d="M10 20v-6h4v6"/>',
  import: '<path d="M10 4h8a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-8"/><path d="M3 12h11"/><path d="m10 8 4 4-4 4"/>',
  load: '<path d="M12 14V3"/><path d="M7.5 7.5 12 3l4.5 4.5"/><path d="M4 16v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"/>',
  lock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
  map: '<rect x="3" y="9" width="6" height="6" rx="1.500"/><rect x="15" y="3" width="6" height="6" rx="1.500"/><rect x="15" y="15" width="6" height="6" rx="1.500"/><path d="M9 12h2.500"/><path d="M15 6h-2a1.500 1.500 0 0 0-1.500 1.500v9A1.500 1.500 0 0 0 13 18h2"/>',
  more: '<path d="M7 10l5 5 5-5"/>',
  nearer: '<path d="M5 12h14"/><path d="M12 5v14"/>',
  next: '<path d="m9 5 7 7-7 7"/>',
  nextChoice: '<path d="m6 6 7 6-7 6"/><path d="M18 5v14"/>',
  note: '<path d="M4 20h4L19.500 8.500a2.800 2.800 0 0 0-4-4L4 16z"/><path d="m13.500 6.500 4 4"/>',
  pause: '<path d="M8 5v14"/><path d="M16 5v14"/>',
  previous: '<path d="m15 5-7 7 7 7"/>',
  previousChoice: '<path d="m18 6-7 6 7 6"/><path d="M6 5v14"/>',
  quickLoad: '<path d="M10 14V3"/><path d="M5.5 7.5 10 3l4.5 4.5"/><path d="M4 20h9"/><path d="m18.5 11-2 4.5h4L18.5 20"/>',
  quickSave: '<path d="M10 3v11"/><path d="M5.5 9.5 10 14l4.5-4.5"/><path d="M4 20h9"/><path d="m18.5 11-2 4.5h4L18.5 20"/>',
  rewind: '<path d="M4 5v5h5"/><path d="M4.600 10A8.200 8.200 0 1 1 4 14.500"/>',
  save: '<path d="M12 3v11"/><path d="M7.5 9.5 12 14l4.5-4.5"/><path d="M4 16v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"/>',
  settings: '<path d="M4 7h8"/><path d="M18 7h2"/><circle cx="15" cy="7" r="3"/><path d="M4 17h2"/><path d="M12 17h8"/><circle cx="9" cy="17" r="3"/>',
  skip: '<path d="M4 6v12l8-6z"/><path d="M13 6v12l8-6z"/>',
  square: '<rect x="5" y="5" width="14" height="14" rx="1"/>',
  time: '<circle cx="12" cy="13" r="8"/><path d="M12 9v4l2.500 2"/><path d="M9.500 2.500h5"/>',
  triangle: '<path d="M12 4.500 21 19H3z"/>',
  unlock: '<rect x="5" y="11" width="14" height="9" rx="2"/><path d="M8 11V8a4 4 0 0 1 7.500-2"/>',
  ways: '<path d="M5 20v-6a4 4 0 0 1 4-4h10"/><path d="m15 6 4 4-4 4"/><path d="M5 10V4"/>',
  whole: '<path d="M4 9V5a1 1 0 0 1 1-1h4"/><path d="M15 4h4a1 1 0 0 1 1 1v4"/><path d="M20 15v4a1 1 0 0 1-1 1h-4"/><path d="M9 20H5a1 1 0 0 1-1-1v-4"/>',
  voice: '<path d="M4 9.500v5h3.500L12 19V5L7.500 9.500z"/><path d="M15.500 9a4.200 4.200 0 0 1 0 6"/><path d="M18.300 6.200a8.200 8.200 0 0 1 0 11.600"/>',
} as const;

export type IconName = keyof typeof DRAWINGS;

/** Those that point the way one reads. Those of players, such as `skip`, point the same way everywhere. */
const ALONG: ReadonlySet<IconName> = new Set(["back", "end", "export", "import", "next", "previous", "ways"]);

/** A drawing as a picture an `Image` shows. */
function picture(drawing: string): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${drawing}</svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const ICONS = Object.fromEntries(
  Object.entries(DRAWINGS).map(([name, drawing]) => [name, picture(drawing)]),
) as Record<IconName, string>;

export interface IconProps {
  name: IconName;
  /** One of the interface's sizes, or points for a drawing that is part of the stage. */
  size?: "sm" | "md" | "lg" | number;
  /** Its color, as a `tint-*` class. */
  class?: string;
}

const SIZES = { sm: "size-4", md: "size-5", lg: "size-6" } as const;

/** A drawing of the one icon family. It never speaks: the control around it has the name. */
export function Icon(props: IconProps) {
  const known = () => (typeof props.size === "number" ? "" : SIZES[props.size ?? "md"]);
  return (
    <Image
      src={ICONS[props.name]}
      accessibilityElementsHidden
      class={`${known()} object-contain ${ALONG.has(props.name) ? "rtl:-scale-x-100" : ""} ${props.class ?? "tint-foreground"}`}
      style={typeof props.size === "number" ? { width: props.size, height: props.size } : {}}
    />
  );
}
