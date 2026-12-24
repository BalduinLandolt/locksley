use locksley::Signals;

#[derive(Signals)]
pub(crate) struct PageSignals {
    #[signals(server)]
    pub(crate) _menu_x: i64,
}

fn main() {}
