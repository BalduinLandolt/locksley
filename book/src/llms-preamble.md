Locksley's template syntax is Maud's with stricter rules. If you know Maud, read
[Coming from Maud](reference/coming-from-maud.md) first: it lists each Maud or HTML habit
that does not compile in Locksley, with the error and the right form.

`locksley check` (the crate `locksley-cli`) reports what the macros reject, and with lints what
compiles and is probably a mistake or has a simpler form. It does not replace `cargo check`,
since it knows no types. [Checking](reference/checking.md) says how to run and configure it,
[Lints](reference/lints.md) shows each lint with a wrong and a right form.
