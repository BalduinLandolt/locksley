//! The staff area's stock page: every edition with its count, the reorder level and the
//! supplier, filterable and sortable, with inline edits.

use locksley::{Html, html, js};

use crate::routes::{Reorder, SetStock, StockPage};
use crate::views::{format, icons, shelf_menu};
use crate::{Shelf, StockFilter, StockRow, Supplier};

pub fn stock_page(rows: &[StockRow], shelves: &[Shelf], filter: &StockFilter) -> Html {
    html! {
        div.staff-head {
            h1 #page-title.page-title tabindex="-1" { "Stock" }
            span.muted {
                (rows.len()) " editions"
                @if filter.is_set() { " match the filter" }
            }
        }
        (filters(shelves, filter))
        div.table-wrap {
            table.stock-table
                .table-dense
                .table-striped
                .table-sticky-head
                .table-with-a-long-modifier
                aria-labelledby=#page-title
            {
                colgroup {
                    col.col-title;
                    col.col-shelf;
                    col.col-num;
                    col.col-num;
                    col.col-supplier;
                    col.col-actions;
                }
                thead {
                    tr {
                        th scope="col" { "Title" }
                        th scope="col" { "Shelf" }
                        th.num scope="col" title="Copies in the shop" { "In stock" }
                        th.num scope="col" title="Reorder when the count falls below this" {
                            "Reorder at"
                        }
                        th scope="col" { "Supplier" }
                        th scope="col" { span.sr { "Actions" } }
                    }
                }
                tbody {
                    @for row in rows { (stock_row(row)) }
                }
            }
        }
    }
}

fn filters(shelves: &[Shelf], filter: &StockFilter) -> Html {
    html! {
        form.filters method="get" action=(StockPage::PATH) {
            label.field {
                "Shelf"
                select.input name="shelf" data-on:change=js!{ el.form.requestSubmit() } {
                    option value="" selected[filter.shelf.is_none()] { "All shelves" }
                    @for shelf in shelves {
                        option value=(shelf.id) selected[filter.shelf == Some(shelf.id)] {
                            (shelf.name)
                        }
                    }
                }
            }
            label.check {
                input
                    type="checkbox"
                    name="low"
                    value="1"
                    checked[filter.low_only] /* low first */
                    data-on:change=js!{ el.form.requestSubmit() };
                " Only low stock"
            }
            input.input
                type="search"
                name="q"
                value=[filter.query.as_deref()]
                placeholder="Title or ISBN";
            noscript { button.btn.btn-small type="submit" { "Filter" } }
        }
    }
}

fn stock_row(row: &StockRow) -> Html {
    let low = row.count < row.reorder_at;
    html! {
        tr #book-(row.book).low[low] "data-isbn"=(row.isbn) {
            td {
                a href=(row.path()) { (row.title) }
                br;
                span.muted.small { (row.author) ", " (row.format.label()) }
            }
            td { span.shelf-dot.(row.shelf_colour) {} " " (row.shelf_name) }
            td.num {
                input.input.input-num
                    type="number"
                    min="0"
                    value=(row.count)
                    aria-label={ "Copies of " (row.title) }
                    data-on:change__debounce.500ms=js!{
                        @put(SetStock { book: row.book }, signals = all)
                    };
            }
            td.num { (row.reorder_at) }
            td { (supplier(&row.supplier)) }
            td.actions {
                @if low {
                    button.btn.btn-small.btn-warn
                        type="button"
                        data-on:click=js!{ @post(Reorder { book: row.book }, signals = none) }
                    {
                        "Reorder"
                    }
                }
                (shelf_menu::trigger_for_book(row.book))
            }
        }
    }
}

fn supplier(supplier: &Supplier) -> Html {
    html! {
        @match supplier {
            Supplier::Publisher(name) => (name),
            Supplier::Wholesaler { name, account } => {
                (name) " "
                span.muted.mono { "#" (account) }
            }
            Supplier::Secondhand => em { "second-hand" },
        }
    }
}

/// The reorder report: one block per supplier, printable.
pub fn reorder_report(groups: &[(Supplier, Vec<StockRow>)]) -> Html {
    html! {
        .report #page-title {
            @for (supplier_value, rows) in groups {
                section.report-group {
                    h2 { (supplier(supplier_value)) }
                    ol {
                        @for row in rows {
                            li {
                                (row.title) ", " (row.reorder_at - row.count.min(row.reorder_at))
                                " copies, ISBN "
                                span.mono { (row.isbn) }
                            }
                        }
                    }
                }
            }
            p.print-note {
                "Printed " (format::date(crate::today())) ". " "Totals do not include open orders."
            }
            button.btn.no-print type="button" onclick="window.print()" { (icons::bag(14)) " Print" }
        }
    }
}

/// The count cell with a colour by level; classes come from the level.
pub fn count_cell(count: u32, reorder_at: u32) -> Html {
    let level = if count == 0 {
        "count-none"
    } else if count < reorder_at {
        "count-low"
    } else {
        "count-ok"
    };
    html! {
        td.num.count.(level) title={ (count) " in stock, reorder at " (reorder_at) } { (count) }
    }
}
