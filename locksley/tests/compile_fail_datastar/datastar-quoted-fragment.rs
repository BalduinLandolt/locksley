// Datastar names are written unquoted; a non-Datastar attribute quotes the whole name.
use locksley::html;

fn main() {
    let x = 1;
    let _ = html! {
        button data-on:"click__debounce.500ms"=(x) {}
        html data-"theme"=(x) {}
        button "data"-on:click=(x) {}
    };
}
