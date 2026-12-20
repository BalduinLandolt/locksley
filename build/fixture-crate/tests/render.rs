//! The generated stubs render `@name(args)` through `js!`.

#[test]
fn row_calls_the_actions() {
    assert_eq!(
        locksley_build_fixture::row().into_string(),
        concat!(
            r#"<li data-on:pointerdown="@pressStart()" data-on:pointerup="@pressReleased()""#,
            r#" data-on:click="$menu_x = @anchorLeft()" data-style:--menu-x="@menuLeft($menu_x)""#,
            r#" data-init="@eightArguments(1, 2, 3, $menu_x, &quot;e&quot;, &quot;f&quot;, true, null)">"#,
            "Row</li>",
        )
    );
}
