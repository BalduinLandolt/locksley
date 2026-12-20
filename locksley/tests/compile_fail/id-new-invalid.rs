// `Id::new` in a constant rejects ids that HTML does not allow, at compile time.
use locksley::Id;

const SPACED: Id = Id::new("a b");
const EMPTY: Id = Id::new("");

fn main() {
    let _ = (SPACED, EMPTY);
}
