// `IdRef` is sealed: an app type cannot become an id reference, since id references
// render through `ToHtml` and markup could add an attribute.
use locksley::{Html, IdRef, Output, ToHtml};

struct Wrapper(Html);

impl ToHtml for Wrapper {
    fn append_html_to(&self, output: &mut Output) {
        self.0.append_html_to(output);
    }
}

impl IdRef for Wrapper {}

fn main() {}
