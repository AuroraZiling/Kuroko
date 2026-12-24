// What the player's system has.

import { platform } from "nsh";

/** Whether an app has windows. Elsewhere, and on the web, a `<Window>` is only its one surface: nothing can move it. */
export const HAS_WINDOWS: boolean = ["windows", "macos", "linux"].includes(platform.os);
