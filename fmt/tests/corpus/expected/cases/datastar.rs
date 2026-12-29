//! Datastar names: modifiers and tags after `__` print glued as written (`.` like
//! `-` and `:`), in short and wrapped heads; a space before a `.` stays.

use locksley::{Html, html};

pub fn datastar(search: &Search, menu: &Menu, x: &Expr) -> Html {
    html! {
        input
            type="search"
            data-on:input__debounce .300ms .leading=(search.run())
            data-bind=(search.signal());
        button data-on:click__throttle.1s.noleading.trailing__prevent__stop=(menu.toggle()) {
            "Menu"
        }
        div data-on-intersect__threshold.25__once=(x) data-ignore__self {}
        div.menu data-style:--menu-x=(menu.x()) data-style:--menu-y=(menu.y()) { "Menu" }
        div.card.card-wide.card-muted
            role="region"
            data-on:keydown__window__debounce.500ms.leading=(menu.on_key())
            data-signals:menu-open__case.camel__ifmissing=(x)
        {
            "long"
        }
        p data-on:click__once .x=(x) { "Tag" }
    }
}
