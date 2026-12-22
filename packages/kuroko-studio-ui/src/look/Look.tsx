import type { JSX } from "nsh";

import { Workbench } from "../shell/Workbench";
import { Preview } from "../stage/Stage";
import type { Rehearsal } from "../stage/rehearsal";
import type { Studio } from "../studio";
import { ExportPanel } from "./Export";
import { HudPanel } from "./Hud";
import { Theme } from "./Theme";

/** How the game looks to its players, and how it gets to them. */
export function Look(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  return (
    <Workbench
      name="look"
      panels={{
        theme: { title: "Theme", icon: "palette", render: () => <Theme studio={studio} /> },
        preview: { title: "Preview", icon: "play", render: () => <Preview rehearsal={rehearsal} /> },
        export: { title: "Export", icon: "export", render: () => <ExportPanel studio={studio} /> },
        hud: { title: "On screen", icon: "variable", render: () => <HudPanel studio={studio} /> },
      }}
      layout={{
        left: { size: 380, layout: { type: "tabs", panels: ["theme", "hud"] } },
        center: { type: "tabs", panels: ["preview"] },
        right: { size: 380, layout: { type: "tabs", panels: ["export"] } },
      }}
    />
  );
}
