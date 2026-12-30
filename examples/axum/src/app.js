// The one script of the page: it imports Datastar and registers the functions that `js!`
// calls as `@name(..)`. Every export is one, declared in `views.rs` with `js_stubs!`.
import { action } from "datastar";

// Whether the running request has brought an answer that Datastar put into the page.
let answered = true;

// The message about a request, for `data-on:datastar-fetch`; `shown` is the one on the page.
// Datastar sends that event at each step of a request. A 4xx or 5xx answer, a network error
// and the last of several repeats have in common that the request finishes without an answer.
export function requestProblem({ evt }, shown) {
  switch (evt.detail.type) {
    case "started":
      answered = false;
      return "";
    case "datastar-patch-elements":
      answered = true;
      return "";
    case "retrying":
      return "The shop does not answer. Trying again.";
    case "finished":
      return answered
        ? ""
        : "That did not work. Reload the page to see what is in the cart, then try again.";
    default:
      return shown;
  }
}

// The element that had the focus when the request started.
let focused = document.body;

// Moves the focus to the element `id` if the answer has removed the element that had it, such
// as a "Remove" button. Otherwise a keyboard user would start again at the top of the page.
export function keepFocus({ evt }, id) {
  if (evt.detail.type === "started") focused = document.activeElement;
  if (
    evt.detail.type === "finished" &&
    !focused.isConnected &&
    document.activeElement === document.body
  ) {
    document.getElementById(id)?.focus();
  }
}

// Whether a click is the second one of a double click.
export function isSecondClick({ evt }) {
  return evt.detail > 1;
}

// Whether the browser shows a page again that it kept in memory, for `data-on:pageshow`.
export function isKeptPage({ evt }) {
  return evt.persisted;
}

const ACTIONS = { requestProblem, keepFocus, isSecondClick, isKeptPage };
for (const [name, apply] of Object.entries(ACTIONS)) action({ name, apply });
