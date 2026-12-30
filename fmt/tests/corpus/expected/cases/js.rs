//! `js!` values: one line when they fit, else one statement per line with `if`
//! bodies indented; signal references (`data-bind=$x`) glued.

use locksley::{Html, html, js};

pub fn bell(open: bool) -> Html {
    html! {
        button.bell
            data-on:click=js!{
                if $pop == POP { $pop = "" } else { @get(MessagesPanel, signals = none) }
            }
            data-attr:aria-expanded=js!{ $pop == POP }
        {
            "Bell"
        }
        input data-bind=$new_title data-indicator=$saving;
        p data-show=js!{ $open && !$busy } { "x" }
        div
            data-on:keydown__window=js!{
                // Close on Escape.
                if evt.key == "Escape" {
                    if $pop == POP_ITEM_MENU { @focusId($menu_from) }
                    $pop = ""
                }
            } {}
        div
            data-on:keydown=js!{
                if evt.key == "Escape" {
                    if $pop == POP_ITEM_MENU { @focusId($menu_from) };
                    $pop = "";
                    @get(ItemMenu { id: item, level }, signals = none)
                }
            } {}
        div
            data-on:click=js!{
                $menu_from = trigger;
                $menu_x = @anchorLeft();
                $menu_y = @anchorBelow();
                @get(ItemMenu { id: item, level }, signals = none)
            } {}
        button data-on:click=js!{ @post(SaveDraft, form, retry = always) } {}
        button
            data-on:click=js!{
                @put(
                    SaveDraft,
                    payload = { title: $title, draft: true },
                    headers = { "X-CSRF-Token": token }
                )
            } {}
        button
            data-on:click=js!{ @post(Publish { id: item }, form = #edit-(item), retry = never) } {}
        button
            data-on:click=js!{
                $saving = true;
                @post(
                    PublishWithNotification { id: item, level },
                    form = # "edit.form",
                    retry = never
                )
            } {}
        pre data-json-signals=js!{ include = [$pop, $(row.signal())], exclude = r"^item\.note$" } {}
        p
            data-on-signal-patch=js!{ $saving = false }
            data-on-signal-patch-filter=js!{
                include = [$title, $description], exclude = [$saving, $pop, $menu_from, $menu_x]
            } {}
        p data-text=js!{ $open ? "Open" : "Shut" } data-style:--menu-x=js!{ @menuLeft($menu_x) } {}
        button
            data-on:click=js!{
                if $a == 1 {
                    $b = 2
                } else if $a == 2 {
                    $b = 3
                } else {
                    $b = 4;
                    $c = "a very long text that makes the line overflow"
                }
            } {}
    }
}

pub fn standalone() -> Js<Stmts> {
    // A `js!` outside `html!` is Rust code to the formatter: left as written.
    js!{ $pop=""   ;   el.focus() }
}
