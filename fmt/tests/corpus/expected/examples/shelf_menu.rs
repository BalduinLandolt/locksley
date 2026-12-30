//! The actions menu of a shelf in the staff area: rename, reorder, hide and archive. One menu
//! element serves all shelves; it opens at the button that was pressed and gives the
//! focus back to it when it closes.

use locksley::{Html, html, js};

use crate::routes::{ArchiveShelf, HideShelf, MoveShelf, RenameShelf, ShelfMenu};
use crate::views::icons;
use crate::{Direction, Shelf, ShelfId};

const POP_MENU: &str = "shelf-menu";

/// The menu button of a shelf row.
pub fn trigger(shelf: &Shelf) -> Html {
    html! {
        button #shelf-(shelf.id)-toggle.iconbtn.row-more
            type="button"
            aria-haspopup="menu"
            aria-controls=#shelf-(shelf.id)-menu
            aria-label={ "Actions for " (shelf.name) }
            data-attr:aria-expanded=js!{
                $pop == POP_MENU && $menu_from == #shelf-(shelf.id)-toggle
            }
            data-on:click=js!{
                if $pop == POP_MENU && $menu_from == #shelf-(shelf.id)-toggle {
                    $pop = ""
                } else {
                    $menu_from = #shelf-(shelf.id)-toggle;
                    $menu_x = @anchorLeft();
                    $menu_y = @anchorBelow();
                    @get(ShelfMenu { shelf: shelf.id }, signals = none)
                }
            }
        {
            (icons::chevron(14, false))
        }
    }
}

/// The menu itself, placed by the signals the trigger set.
pub fn menu(shelf: &Shelf, first: bool, last: bool) -> Html {
    let close = js! { $pop = ""; @focusId($menu_from) };
    html! {
        div #shelf-(shelf.id)-menu.menu.menu-floating
            role="menu"
            aria-labelledby=#shelf-(shelf.id)-toggle
            data-show=js!{ $pop == POP_MENU }
            data-style:--menu-x=js!{ @menuLeft($menu_x) }
            data-style:--menu-y=js!{ @menuTop($menu_y) }
            data-on:keydown=js!{ if evt.key == "Escape" { close } }
        {
            button.menu-item
                role="menuitem"
                type="button"
                data-on:click=js!{ $renaming = true; @focusId(#shelf-(shelf.id)-toggle) }
            {
                "Rename"
            }
            @if !first {
                button.menu-item
                    role="menuitem"
                    type="button"
                    data-on:click=js!{
                        @post(
                            MoveShelf { shelf: shelf.id, direction: Direction::Up },
                            signals = none
                        )
                    }
                {
                    "Move up"
                }
            }
            @if !last {
                button.menu-item
                    role="menuitem"
                    type="button"
                    data-on:click=js!{
                        @post(
                            MoveShelf { shelf: shelf.id, direction: Direction::Down },
                            signals = none
                        )
                    }
                {
                    "Move down"
                }
            }
            hr.menu-rule;
            button.menu-item
                role="menuitem"
                type="button"
                data-on:click=js!{ @post(HideShelf { shelf: shelf.id }) }
            {
                @if shelf.hidden {
                    "Show in the shop"
                } @else {
                    "Hide from the shop"
                }
            }
            button.menu-item.menu-danger
                role="menuitem"
                type="button"
                aria-describedby=(
                    #shelf-(shelf.id)-toggle /* the row */
                    #page-title
                )
                data-on:click=js!{
                    @post(ArchiveShelf { shelf: shelf.id }, signals = none);
                    $pop = ""
                }
            {
                "Archive"
            }
        }
    }
}

/// The rename field that replaces the shelf's name while `$renaming` holds.
pub fn rename(shelf: &Shelf) -> Html {
    html! {
        form.rename
            style="display:none"
            data-show=js!{ $renaming }
            data-on:submit__prevent=js!{
                @put(RenameShelf { shelf: shelf.id }, signals = all);
                $renaming = false
            }
        {
            label.sr for=#shelf-(shelf.id)-toggle { "New name" }
            input.input.input-inline
                type="text"
                value=(shelf.name)
                maxlength="60"
                data-bind=$shelf_name
                data-on-intersect=js!{ el.focus() }
                data-on:keydown=js!{
                    if evt.key == "Escape" { $renaming = false; $shelf_name = (shelf.name.clone()) }
                };
            button.btn.btn-small
                type="submit"
                data-attr:disabled=js!{
                    $shelf_name.trim() == "" || $shelf_name == (shelf.name.clone())
                }
            {
                "Save"
            }
        }
    }
}

/// The phone variant: the same entries in a bottom sheet.
pub fn sheet(shelf: &Shelf) -> Html {
    html! {
        div.sheet
            role="dialog"
            aria-modal="true"
            aria-labelledby=(
                #shelf-(shelf.id)-toggle
                #page-title
                #shelf-(shelf.id)-menu
                #search-hint
            )
            data-show=js!{ $pop == POP_MENU }
        {
            div.sheet-handle aria-hidden="true" {}
            p.sheet-title { (shelf.name) }
            ul.sheet-list {
                li {
                    button.sheet-item
                        type="button"
                        data-on:click=js!{ $renaming = true; $pop = "" }
                    {
                        "Rename"
                    }
                }
                li {
                    button.sheet-item
                        type="button"
                        data-on:click=js!{ @post(HideShelf { shelf: shelf.id }) }
                    {
                        "Hide"
                    }
                }
                li {
                    button.sheet-item.menu-danger
                        type="button"
                        data-on:click=js!{ @post(ArchiveShelf { shelf: shelf.id }, signals = none) }
                    {
                        "Archive"
                    }
                }
            }
            button.btn.btn-ghost.btn-wide type="button" data-on:click=js!{ $pop = "" } { "Cancel" }
        }
    }
}

/// The id of a shelf's menu, for answers that patch it.
pub fn menu_id(shelf: ShelfId) -> locksley::Id<'static> {
    locksley::id! {shelf-(shelf)-menu}
}
