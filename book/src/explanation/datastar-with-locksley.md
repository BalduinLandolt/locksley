# Datastar with Locksley

Datastar's team states how it means Datastar to be used in the
[Tao of Datastar](https://data-star.dev/guide/the_tao_of_datastar) (which calls itself "a
set of opinions from the core team"), in the docs and in talks. This chapter collects
those recommendations and what they mean for Locksley templates. An unmarked
recommendation is stated by the docs or the Tao; **opinion** marks one that only a talk
makes; **lint** names the lint of [`locksley check`](../reference/checking.md) that reports the
opposite. Talk links carry a timestamp; the point is made within a minute after it. "SSW" is
Delaney Gillilan's talk "Put State in the Right Place"; the other talks are named by
show.

## State in the right place

- Most state lives in the backend; it is the source of truth and decides what the user
  can do next ([Tao](https://data-star.dev/guide/the_tao_of_datastar#state-in-the-right-place),
  [backend requests](https://data-star.dev/guide/backend_requests)).
- **opinion**: "facts near the authority, rendering near perception, intent near the
  user" ([SSW](https://www.youtube.com/watch?v=W7Ki3aXgmZU&t=780)); backend state means
  authoritative state, the cursor position belongs to the user
  ([Talk Python](https://www.youtube.com/watch?v=SFc74eFhKBY&t=1523)).
- In Locksley terms: a view takes a read model and renders it; the template holds no
  domain state, and nothing in the browser is the truth about a record.

## Signals sparingly, in their roles

- Use signals for user interactions (showing and hiding) and for sending new state
  (inputs bound with `data-bind`). Many signals mean frontend state management; favour
  fetching current state from the backend over preloading it
  ([Tao](https://data-star.dev/guide/the_tao_of_datastar#use-signals-sparingly)).
- **opinion**: "most of the time people go to signals too early"; a backend value is
  rendered and changed through a command
  ([go podcast](https://www.youtube.com/watch?v=SbR7ex0fA7I&t=778)).
- **opinion**: instant intent is the canonical role: on submit, disable the button and
  show "saving" in the same frame; the server sends the outcome
  ([SSW](https://www.youtube.com/watch?v=W7Ki3aXgmZU&t=1558)). The form in
  [A Datastar form](../tutorial/datastar-form.md) does this.
- **opinion**: write relationships, not update code (`data-computed`,
  `data-attr:disabled` from a condition)
  ([go podcast](https://www.youtube.com/watch?v=SbR7ex0fA7I&t=733)).
- Declare signals with their type (`data-signals`); an undeclared one starts as `""`
  ([signals](https://data-star.dev/guide/reactive_signals)). Signals starting with `_`
  are local and not sent ([backend requests](https://data-star.dev/guide/backend_requests)).
  In Locksley, `derive(Signals)` declares them with their types.
- **opinion**: the team reports about five local signals across eighty components in its
  Stellar UI work ([Datastar 1.0](https://www.youtube.com/watch?v=T6uwri94ylk&t=2322));
  an anecdote, not a norm.
- Tension: the docs send all signals with every request "by design" and call partial
  signals not recommended, yet offer `filterSignals` "if you must"; the `_` prefix is the
  sanctioned way to keep one local
  ([backend requests](https://data-star.dev/guide/backend_requests)). In Locksley, an action
  can send a checked [list of signals](../reference/js.md#a-list-of-signals).
- Tension: client drafts (edits kept local until submit) are a fair counterpoint; the
  answer in the talk is to post intents as they happen and let the server batch, while
  signals plus one final submit fit a true draft
  ([Software Unscripted](https://www.youtube.com/watch?v=CpLEVZ3r5mM&t=3304)).

## Fat morph and stable ids

- Send big chunks, up to `<html>`, and let the morph keep what did not change
  ([Tao](https://data-star.dev/guide/the_tao_of_datastar#in-morph-we-trust)).
  **opinion**: send the whole page or region, not the changed part
  ([go podcast](https://www.youtube.com/watch?v=SbR7ex0fA7I&t=3513)).
- Patched elements are matched by their id: patched roots, and nested elements whose
  state must survive (focus, inputs), carry stable ids
  ([SSE events](https://data-star.dev/reference/sse_events)). **opinion**: derive the id
  from the record, never from a loop index
  ([Software Unscripted](https://www.youtube.com/watch?v=CpLEVZ3r5mM&t=1590)). In
  Locksley, fixed regions use `ids!`; records use a family (`#book-(id)`, declared
  `book-(i64)`), not `Id::new(&format!("book-{}", id))`. For loop indexes:
  **lint** [`id_from_loop_index`](../reference/lints.md#id_from_loop_index).
- A subtree the client owns gets `data-ignore-morph`; an attribute the user changes
  (`open` on `<details>`) gets `data-preserve-attr`
  ([attributes](https://data-star.dev/reference/attributes)).
- Tension: in the load-more how-to a button's `data-on:click` sends `@get` with an
  `offset` signal from `data-signals`, and the server patches the selector `#list` in
  mode `append`; the how-to calls the default (outer) generally recommended and append
  the fit for this case ([how-to](https://data-star.dev/how_tos/load_more_list_items)).
  Triggering it with `data-on-intersect__once` on the last row is a suggestion of this
  book, not the how-to's.
- **opinion**: re-query and send everything; full state heals dropped updates
  ([Talk Python](https://www.youtube.com/watch?v=SFc74eFhKBY&t=2038)).

## Page, stream and command (CQRS)

One long-lived read request receives updates; writes are short separate requests
([Tao](https://data-star.dev/guide/the_tao_of_datastar#cqrs)). The page renders, opens
one stream with `data-init`, sends commands as POSTs, and the stream patches the new
state:

```rust
# use std::fmt;
use locksley::{Html, html};

# mod id {
#     locksley::ids! { cart, cart-item-(u32) }
# }
# pub enum Route { CartStream, Remove(u32) }
# impl fmt::Display for Route {
#     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
#         match self {
#             Self::CartStream => f.write_str("/cart/stream"),
#             Self::Remove(id) => write!(f, "/cart/{id}/remove"),
#         }
#     }
# }
# impl locksley::js::Route for Route {}
pub struct Item {
    pub id: u32,
    pub title: &'static str,
}

pub fn cart(items: &[Item]) -> Html {
    html! {
        section #cart data-init=js!{ @get(Route::CartStream, signals = none) } {
            ul {
                @for item in items {
                    li #cart-item-(item.id) {
                        (item.title)
                        button data-on:click=js!{ @post(Route::Remove(item.id)) } {
                            "Remove"
                        }
                    }
                }
            }
        }
    }
}
# let html = cart(&[Item { id: 7, title: "Dune" }]).into_string();
# assert!(html.starts_with(
#     r#"<section id="cart" data-init="@get(&quot;/cart/stream&quot;, {filterSignals: {include: /^$/}})">"#
# ));
# assert!(html.contains(r#"<button data-on:click="@post(&quot;/cart/7/remove&quot;)">Remove</button>"#));
```

- **opinion**: on connect the stream patches the full view at once, then after every
  change ([meetup](https://www.youtube.com/watch?v=xN30XVJpwLU&t=3275),
  [go podcast](https://www.youtube.com/watch?v=SbR7ex0fA7I&t=1006)).
- Fetch an edit form from the server when the user asks for it instead of preloading a
  hidden one ([Tao](https://data-star.dev/guide/the_tao_of_datastar#use-signals-sparingly),
  [Talk Python](https://www.youtube.com/watch?v=SFc74eFhKBY&t=2688)).
- Answer with `text/event-stream`; the SDKs handle the format
  ([Tao](https://data-star.dev/guide/the_tao_of_datastar#sse-responses)). **opinion**:
  never hand-write SSE framing ([Talk Python](https://www.youtube.com/watch?v=SFc74eFhKBY&t=3339)).
  Tension: plain `text/html` responses work too
  ([Talk Python](https://www.youtube.com/watch?v=SFc74eFhKBY&t=1251)), and the 1.0
  announcement calls the SDK optional.
- **opinion**: the server batches and throttles updates; clients do not poll shared
  data ([SSW](https://www.youtube.com/watch?v=W7Ki3aXgmZU&t=1786)). Tension: the docs
  have a polling how-to with `data-on-interval`
  ([how-to](https://data-star.dev/how_tos/poll_the_backend_at_regular_intervals)). Poll
  only a resource that has no stream.
  **lint** [`polling`](../reference/lints.md#polling).
- **opinion**: users never see a 4xx or 5xx; answer 200 with content that shows what
  they can do now ([go podcast](https://www.youtube.com/watch?v=SbR7ex0fA7I&t=1737)).

## Loading indicators, not optimistic updates

- Show that an action is in progress and confirm success only from the backend; an
  optimistic update deceives the user when it fails
  ([Tao](https://data-star.dev/guide/the_tao_of_datastar#optimistic-updates)). Use
  `data-indicator` for a request whose response carries the patch; with CQRS, mark the
  element on click and let the stream's morph clear it
  ([Tao](https://data-star.dev/guide/the_tao_of_datastar#loading-indicators)).
- **opinion**: optimistic updates "are a lie", even in demos
  ([Talk Python](https://www.youtube.com/watch?v=SFc74eFhKBY&t=2228)).

## Links and history

- Navigate with `<a href>`, or a redirect from the backend; each page is a resource and
  the browser keeps the history. Managing history yourself adds complexity
  ([Tao](https://data-star.dev/guide/the_tao_of_datastar#browser-history),
  [page navigation](https://data-star.dev/guide/the_tao_of_datastar#page-navigation)).
- **opinion**: tabs are separate pages behind links, smoothed by CSS view transitions
  ([go podcast](https://www.youtube.com/watch?v=SbR7ex0fA7I&t=3237)).
- **opinion**: rewriting the URL of a live page is a code smell, which is why
  replace-URL is only in Datastar Pro
  ([go podcast](https://www.youtube.com/watch?v=SbR7ex0fA7I&t=2099)).

## Small expressions

- Logic that does not fit a short `data-*` expression goes into an external script or a
  web component: "props down, events up". Doing too much in expressions means "you are
  probably overcomplicating it" ([expressions](https://data-star.dev/guide/datastar_expressions)).
- **opinion**: a web component takes props through `data-attr` and reports back through
  events (`data-on`) or `data-bind` ([SSW](https://www.youtube.com/watch?v=W7Ki3aXgmZU&t=1649),
  [Datastar 1.0](https://www.youtube.com/watch?v=T6uwri94ylk&t=954)).
- **opinion**: use as little Datastar as possible and lean on the browser (`popover`,
  `<details>`, `<dialog>`, forms) ([Talk Python](https://www.youtube.com/watch?v=SFc74eFhKBY&t=558)).
- Tension: a meetup speaker feeds a map widget's markers from server-patched JSON signals
  and calls it "this might be blasphemy"
  ([meetup](https://www.youtube.com/watch?v=xN30XVJpwLU&t=2262)); fine for a third-party
  widget's data, not for page UI.
- In Locksley, `js!` holds the small expressions: its grammar has no arithmetic, no
  loops, no functions and no globals, and every error outside it points to a JS
  function, registered as a Datastar action and called as `@name(..)`
  ([Declare JS actions with `js_stubs!`](../how-to/js-actions.md)).

## Security

- Expressions run as JavaScript; never trust user input in them
  ([security](https://data-star.dev/reference/security)). In `js!` a Rust value is JSON
  data and a `String` in statement position does not compile; `Js` has no constructor
  from a string. Locksley escapes attribute values for HTML only, so an app `Expression`
  type built with `format!` from user text is still script: keep the text fixed and
  carry the value in a signal (patched by the server or bound with `data-bind`).
- Signals are visible and editable in the browser: no secrets in them, and the server
  checks everything it receives ([security](https://data-star.dev/reference/security)).
  **opinion**: "the thing about trusting the front end is you shouldn't"
  ([meetup](https://www.youtube.com/watch?v=xN30XVJpwLU&t=145)).
- CSP: by default Datastar compiles expressions with `Function()`, so `script-src` needs
  `'unsafe-eval'`. CSP mode is `data-nonce` on `<html>` with a fresh nonce per full page
  ([security](https://data-star.dev/reference/security)); the 1.0.5 bundle reads it from
  the document element, fails on an empty one, and removes the attribute. Locksley
  rejects a literal nonce and `data-nonce` on any other element.

## Compression and HTTP/2

- Compress the stream, Brotli preferred; ratios of 200:1 are "not uncommon"
  ([Tao](https://data-star.dev/guide/the_tao_of_datastar#compression)). **opinion**:
  compression on a long-lived stream is what makes fat morph cheap
  ([go podcast](https://www.youtube.com/watch?v=SbR7ex0fA7I&t=1144)).
- **opinion**: serve HTTP/2 or later: HTTP/1.1 allows six connections per origin, and
  long-lived streams in several tabs use them up
  ([Software Unscripted](https://www.youtube.com/watch?v=CpLEVZ3r5mM&t=3855); the
  official docs do not say this, community material does).
- Keep the defaults of the request actions (retry, cancellation, closing hidden tabs' GET
  streams) unless there is a reason
  ([Tao](https://data-star.dev/guide/the_tao_of_datastar#start-with-the-defaults),
  [actions](https://data-star.dev/reference/actions)).
- **opinion**: SSE, not WebSockets: "nowadays, please don't"
  ([SSW](https://www.youtube.com/watch?v=W7Ki3aXgmZU&t=2469)).
- Tension: the team calls the 1.0 API frozen and pinning "not as necessary"
  ([Datastar 1.0](https://www.youtube.com/watch?v=T6uwri94ylk&t=4243)); Locksley still
  checks against one pinned version (1.0.5) so its table and the bundle stay in step
  ([Datastar versions](../reference/datastar.md#datastar-versions)).

## SPA habits

The team reports that language models are overfit to React and SPA code and fail on
Datastar, even with the whole spec in context
([Talk Python](https://www.youtube.com/watch?v=SFc74eFhKBY&t=3764)). Each habit and what
to do instead:

- **Client routing** (click handlers that swap the page, `href="#"` plus `data-on`):
  link with `<a href>`, redirect from the backend. For `href="#"`:
  **lint** [`client_routing`](../reference/lints.md#client_routing).
- **History management** (`pushState`, rewriting query parameters on a live page): a URL
  names a resource; view preferences such as the last tab go in a cookie.
- **Client-held domain state** (records in signals, a client store): render from the
  source of truth and change it through commands.
- **Optimistic UI** (marking a book as bought before the server answers): an indicator
  and the server's patch.
- **Large inline expressions**: a function in a JS file or a web component, called from a
  short expression.
- **JSON APIs feeding client rendering**: the handler renders `Html` and patches
  elements; there is no JSON endpoint for views.
- Also: a preloaded hidden edit form, per-row patches where the region would do, client
  polling of shared data, ids from loop indexes, WebSockets.

Optimistic toggling and client routing, written as an SPA habit would write them, do not
compile in Locksley: Datastar values are typed, not strings.

```rust,compile_fail
// wrong: optimistic toggle and client routing (the expression text, as rendered)
let markup = locksley::html! {
    input type="checkbox" data-on:change="el.closest('li').classList.add('done'); @post('/books/7/buy')";
    a href="#" data-on:click="history.pushState({}, '', '/settings'); @get('/settings')" { "Settings" }
};
```
