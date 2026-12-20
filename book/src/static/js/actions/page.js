// Focuses the element with this id, if it is on the page.
export function focusId(_, id) {
  document.getElementById(id)?.focus();
}
