const WIDTH = 276;

/**
 * The left edge for `--menu-x`: `x` clamped so the menu stays inside the viewport.
 *
 * @param {number} x
 * @returns {string}
 */
export function menuLeft(_, x) {
  return Math.max(8, Math.min(x, innerWidth - WIDTH)) + "px";
}

/** The left edge of the element that opened the menu. */
export function anchorLeft({ el }) {
  return Math.round(el.getBoundingClientRect().left);
}
