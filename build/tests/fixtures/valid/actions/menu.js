// The task menu's position.

const WIDTH = 276;
const MARGIN = 8;

/**
 * The left edge for `--menu-x`: `x` clamped so the menu stays inside the
 * viewport.
 *
 * A second paragraph that the stub leaves out.
 *
 * @param {number} x the pointer's or the trigger's left edge
 * @returns {string} a CSS length
 */
export function menuLeft(_, x) {
  return clamp(x, innerWidth - WIDTH) + "px";
}

/** The trigger's left edge, from the element that opened the menu. */
export function anchorLeft({ el }) {
  return el.getBoundingClientRect().left;
}

/**
 * A long name, so the stub's call breaks as rustfmt breaks it.
 *
 * @param {number} top
 * @param {number} height
 * @returns {number}
 */
export function anchorBelowTheTriggerEdge(_, top, height) {
  return top + height;
}

function clamp(value, max) {
  return Math.max(MARGIN, Math.min(value, max));
}
