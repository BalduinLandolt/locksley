const WIDTH = 276;
const MARGIN = 8;

// The left edge for `--menu-x`: `x` clamped so the menu stays inside the viewport.
export function menuLeft(_, x) {
  return Math.max(MARGIN, Math.min(x, innerWidth - WIDTH)) + "px";
}
