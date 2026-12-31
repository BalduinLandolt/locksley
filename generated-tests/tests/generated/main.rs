//! Property tests on generated input.
//!
//! - `output`: a value spliced into a template never changes the document an HTML parser
//!   builds from it, apart from the value itself.
//! - `raw_text`: the same for values directly inside `script` and `style`.
//! - `round_trip`: parsing and printing, and formatting, keep a template.
//! - `json`: strings in `js!` values and signals survive the JSON encoding.
//! - `migrate` (not generated): `locksley migrate` keeps what a template renders.
//!
//! The seed is fixed, so a run gives the same result until the code or a generator
//! changes. `just test-generated` runs more cases with a new seed. Copy the minimal input
//! of a failure into an ordinary `#[test]` next to the property: it stays valid when a
//! generator changes, which a stored seed does not.

mod document;
mod json;
#[cfg(not(feature = "strict-values"))]
mod migrate;
mod output;
mod raw_text;
mod round_trip;
mod strings;
mod templates;

use proptest::test_runner::{Config, RngSeed};

/// `PROPTEST_CASES` cases (256) from the seed `PROPTEST_RNG_SEED` (0).
fn config() -> Config {
    let mut config = Config {
        failure_persistence: None,
        ..Config::default()
    };
    if config.rng_seed == RngSeed::Random {
        config.rng_seed = RngSeed::Fixed(0);
    }
    config
}
