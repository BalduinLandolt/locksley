use locksley::js;

fn main() {
    let _ = js! { $pop === "x" };
    let _ = js! { $pop !== "x" };
}
