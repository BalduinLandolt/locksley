const LONG_PRESS_MS = 500;

/**
 * For a touch or pen: after LONG_PRESS_MS without a release, dispatches `longpress`.
 */
export function pressStart({ el, evt }) {
  if (evt.pointerType === "mouse") return;
  clearTimeout(el._lp);
  el._lp = setTimeout(() => {
    el.dataset.lp = "1";
    el.dispatchEvent(new MouseEvent("longpress"));
  }, LONG_PRESS_MS);
}

export function pressReleased({ el }) {
  clearTimeout(el._lp);
}

/**
 * Formats a date as `d.m.yyyy`.
 *
 * @param {string} date an ISO date
 * @param short
 * @param {boolean} withWeekday
 * @param {*} locale
 */
export function shortDate(ctx, date, short, withWeekday, locale) {
  const parts = date.split("-");
  return short ? `${+parts[2]}.${+parts[1]}.` : `${+parts[2]}.${+parts[1]}.${parts[0]}`;
}

/**
 * @param {string} type the event type, a Rust keyword as parameter name
 * @returns {void}
 */
export function dispatchOn({ el, evt, error, cleanups }, type) {
  el.dispatchEvent(new Event(type));
}
