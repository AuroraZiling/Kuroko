import { type JSX, Text, View } from "nsh";
import { DockArea, type DockAreaLayout, type DockAreaRef } from "nsh/base";

import { remember, settings } from "../settings";
import { IconButton, Icon, type IconName } from "../ui";

export interface Panel {
  title: string;
  icon: IconName;
  render: () => JSX.Element;
}

export interface WorkbenchProps {
  /** Under what name its arrangement is remembered. */
  name: string;
  panels: { [id: string]: Panel };
  layout: DockAreaLayout;
  ref?: (area: DockAreaRef) => void;
}

/** Every panel of a layout. */
function panelsOf(layout: DockAreaLayout): string[] {
  type Node = DockAreaLayout["center"];
  const of = (node: Node | undefined): string[] => {
    if (node === undefined) return [];
    return node.type === "tabs" ? [...node.panels] : node.children.flatMap((child) => of(child));
  };
  return [layout.center, layout.left?.layout, layout.right?.layout, layout.bottom?.layout].flatMap((node) => of(node ?? undefined));
}

/** Panels the writer arranges: tabs, splits and docks, as they were left the last time. */
export function Workbench(props: WorkbenchProps) {
  const known = Object.keys(props.panels).sort().join();
  const kept = () => {
    const layout = settings().layouts[props.name];
    // One from before a panel came or went is of no use.
    return layout !== undefined && panelsOf(layout).sort().join() === known ? layout : props.layout;
  };
  return (
    <DockArea
      ref={props.ref}
      class="flex-1 bg-panel"
      layout={kept()}
      onLayoutChange={({ layout }) => remember({ layouts: { ...settings().layouts, [props.name]: layout } })}
      panels={Object.keys(props.panels).map((id) => ({ id, closable: false }))}
      handleClass="bg-border transition-colors duration-120 group-hover:bg-ring group-active:bg-ring"
      tabBarClass="h-8 flex-row items-center border-b border-border bg-background/60"
      tabClass="group h-8 flex-row items-center gap-1.5 border-b-2 border-transparent px-3 transition-colors duration-120 selected:border-accent selected:bg-panel focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
      dropIndicatorClass="rounded-(--radius-control) border-2 border-accent bg-chosen"
      renderTab={(tab) => {
        const panel = props.panels[tab.panel]!;
        return (
          <View class="flex-row items-center gap-1.5">
            <Icon name={panel.icon} size="sm" class="tint-faint group-selected:tint-accent" />
            <Text class="text-xs font-medium text-muted-foreground group-hover:text-foreground group-selected:text-foreground">
              {panel.title}
            </Text>
          </View>
        );
      }}
      renderDragPreview={(tab) => (
        <View class="rounded-(--radius-control) border border-border bg-popover px-3 py-1.5 shadow-lg">
          <Text class="text-xs font-medium text-popover-foreground">{props.panels[tab.panel]!.title}</Text>
        </View>
      )}
      renderPanel={(panel) => <View class="flex-1 bg-panel">{props.panels[panel.id]?.render()}</View>}
    />
  );
}

/** Opens and closes a dock. */
export function DockButton(props: { icon: IconName; label: string; keys?: string; onPress: () => void }) {
  return <IconButton icon={props.icon} label={props.label} keys={props.keys} onPress={props.onPress} />;
}
