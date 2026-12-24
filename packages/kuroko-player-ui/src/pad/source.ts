// Where the controllers are heard: the runtime listens to a desktop's, and the page has a browser's.

import { KurokoPads } from "kuroko/runtime";

import type { PadEvent } from "./buttons";

/** The controllers of a device. */
export interface PadSource {
  /** Tells what happens on them until the function it returns is called. */
  listen(hear: (event: PadEvent) => void): () => void;
}

/** The controllers of a desktop. A phone has none. */
export function nativePads(): PadSource {
  return {
    listen(hear) {
      const pads = KurokoPads.open();
      let over = false;
      void (async () => {
        while (!over) {
          const events = (await pads.next()) as PadEvent[] | null;
          if (events === null) return;
          for (const event of events) if (!over) hear(event);
        }
      })();
      return () => {
        over = true;
        pads.close();
      };
    },
  };
}

interface WebPad {
  index: number;
  id: string;
  mapping: string;
  connected: boolean;
  buttons: readonly { value: number }[];
  axes: readonly number[];
}

/** The part of the page's window this uses: NSH runs apps in a hidden frame of it, which hears of no controller. */
interface PageWindow {
  navigator: { getGamepads?: () => (WebPad | null)[] };
  addEventListener(type: string, listener: () => void): void;
  removeEventListener(type: string, listener: () => void): void;
}

/** The controllers of a browser. It shows them to a page once a button was pressed there. */
export function webPads(): PadSource {
  const shown = globalThis as unknown as PageWindow & { parent?: PageWindow };
  const page = shown.parent ?? shown;
  return {
    listen(hear) {
      if (page.navigator.getGamepads === undefined) return () => {};
      const reader = KurokoPads.open();
      let frame = 0;
      const look = () => {
        // Others have their buttons somewhere else on each.
        const pads = page.navigator.getGamepads!().filter((pad) => pad?.connected && pad.mapping === "standard") as WebPad[];
        const there = pads.map(({ index, id, buttons, axes }) => ({ index, id, buttons: buttons.map(({ value }) => value), axes: [...axes] }));
        for (const event of reader.read(performance.now(), there) as unknown as PadEvent[]) hear(event);
        // Nothing needs to be looked at until one comes back.
        frame = there.length > 0 ? requestAnimationFrame(look) : 0;
      };
      const found = () => {
        if (frame === 0) look();
      };
      page.addEventListener("gamepadconnected", found);
      found();
      return () => {
        cancelAnimationFrame(frame);
        page.removeEventListener("gamepadconnected", found);
      };
    },
  };
}
