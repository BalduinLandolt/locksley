const LONG_PRESS_MS = 500;

/** Starts a long press for a touch or pen; it dispatches `longpress` after the hold. */
export function pressStart({ el, evt }) {
  if (evt.pointerType === "mouse") return;
  clearTimeout(el._lp);
  el._lp = setTimeout(() => {
    el.dispatchEvent(new MouseEvent("longpress", { clientX: evt.clientX, clientY: evt.clientY }));
  }, LONG_PRESS_MS);
}

/** - [a]: https://example.com/a (a summary that would be a nested reference definition) */
export function pressReleased({ el }) {
  clearTimeout(el._lp);
}
