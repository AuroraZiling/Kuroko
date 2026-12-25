import { type JSX, signal, View } from "nsh";

export interface KeptProps {
  shown: boolean;
  /** While it is not shown, it only steps aside: what is dragged out of it goes on being dragged. */
  aside?: boolean;
  /** It is as high as what it shows, and leaves the rest to what is below it. */
  fits?: boolean;
  children: () => JSX.Element;
}

/** Keeps what was looked at as it was left. */
export function Kept(props: KeptProps): JSX.Element {
  const seen = signal(false);
  const look = () => (props.shown ? (props.fits ? "shrink-0" : "flex-1") : props.aside ? "pointer-events-none absolute inset-0 opacity-0" : "hidden");
  return (
    <If when={props.shown || seen()}>
      {() => {
        queueMicrotask(() => seen.set(true));
        return <View class={look()}>{props.children()}</View>;
      }}
    </If>
  );
}
