// What `kuroko` writes for the example in `.kuroko/ui`, as far as its receiver takes it.

declare module "kuroko/ui" {
  type Base = import("../src/runtime/game-ui").CallProps;

  interface Station {
    id: string;
    name: string;
    at: number;
    width: number;
    night_1: string;
    night_2?: string;
    night_3?: string;
  }

  export interface CallProps extends Omit<Base, "records"> {
    records(collection: "stations"): readonly Station[];
  }
}
