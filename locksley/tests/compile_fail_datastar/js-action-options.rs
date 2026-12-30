use locksley::{js, js::Route};

mod id {
    locksley::ids! { edit, row-(u32) }
}

struct Save;

impl std::fmt::Display for Save {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("/save")
    }
}

impl Route for Save {}

fn main() {
    // Unknown options, one of them Datastar's own name.
    let _ = js! { @post(Save, contentType = "form") };
    let _ = js! { @post(Save, from) };
    // Datastar's options object.
    let _ = js! { @post(Save, { retry: "never" }) };
    // No option after the comma.
    let _ = js! { @post(Save,) };
    // Wrong values.
    let _ = js! { @post(Save, signals = some) };
    let _ = js! { @post(Save, signals = $q) };
    let _ = js! { @post(Save, signal = [$q]) };
    let _ = js! { @post(Save, signals = ["q"]) };
    let _ = js! { @post(Save, signals = [$(Save)]) };
    let _ = js! { @post(Save, form = "#edit") };
    let _ = js! { @post(Save, retry = sometimes) };
    let _ = js! { @post(Save, retry = "never") };
    let _ = js! { @post(Save, retry) };
    let _ = js! { @post(Save, form =) };
    // A form sends no signals.
    let _ = js! { @post(Save, form, signals = none) };
    let _ = js! { @post(Save, retry = never, retry = never) };
    // A missing comma.
    let _ = js! { @post(Save, form retry = never) };
    // `@get` states what it sends.
    let _ = js! { @get(Save, retry = never) };
    // `null` is not Datastar's default.
    let _ = js! { @post(Save, openWhenHidden = null) };
    let _ = js! { @post(Save, retryMaxCount = null) };
    let _ = js! { @post(Save, retryInterval) };
    let _ = js! { @post(Save, requestCancellation = "cleanup") };
    let _ = js! { @post(Save, openWhenHidden) };
    let _ = js! { @post(Save, requestCancellation) };
    let _ = js! { @post(Save, retryInterval = 1000 * 2) };
    // Nothing to tune.
    let _ = js! { @post(Save, retryInterval = 500, retryMaxCount = 3, retry = never) };
    // The kinds.
    let _ = js! { @post(Save, openWhenHidden = 1) };
    let _ = js! { @post(Save, openWhenHidden = @post(Save)) };
    let _ = js! { @post(Save, retryInterval = "2s") };
    let _ = js! { @post(Save, retryMaxWait = 2s) };
    let _ = js! { @post(Save, retryMaxCount = 5s) };
    // The form's id is checked like every other id.
    let _ = js! { @post(Save, form = #edti) };
    let _ = js! { @post(Save, form = #Edit) };
    let _ = js! { @post(Save, form = #row-()) };
    let _ = js! { @post(Save, form = #row-("x")) };
}
