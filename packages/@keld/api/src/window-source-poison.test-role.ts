/** Host census cannot depend on application-owned Array prototype methods. */
import { WindowSource } from "./window-source.ts";

const source = new WindowSource(() => {});
const state = {
  bounds: { x: 0, y: 0, width: 320, height: 240 },
  focused: true,
  maximized: false,
  full_screen: false,
};
for (const id of [7, 3, 5]) {
  source.apply({
    variant: "Created",
    window: { id, incarnation: BigInt(id) },
    state,
    pending_close: null,
  });
}
const retired = {
  variant: "Destroyed" as const,
  window: { id: 5, incarnation: 5n },
};
source.apply(retired);
source.dispatch(retired);

const filter = Array.prototype.filter;
const sort = Array.prototype.sort;
let ids: number[];
let frozen: boolean;
try {
  Array.prototype.filter = (() => []) as typeof Array.prototype.filter;
  Array.prototype.sort = (() => []) as typeof Array.prototype.sort;
  const census = source.all();
  frozen = Object.isFrozen(census);
  ids = [];
  for (let i = 0; i < census.length; i += 1)
    ids[ids.length] = census[i]!.window.id;
} finally {
  Array.prototype.filter = filter;
  Array.prototype.sort = sort;
}
if (!frozen || ids.length !== 2 || ids[0] !== 3 || ids[1] !== 7) {
  throw new Error(
    `authenticated census hidden or unordered: ${JSON.stringify(ids)}`,
  );
}
console.log(JSON.stringify({ ids, frozen }));
