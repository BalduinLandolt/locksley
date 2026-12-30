//! The Datastar table (`locksley_syntax::datastar::DATASTAR`) against its source: the
//! facts of one Datastar release in `tests/data/datastar.facts` (attribute plugins with
//! their key and value rules, the attributes the core reads itself). The test fails if
//! the file is missing or holds too few entries, so a format change cannot make it pass
//! silently.
//!
//! The facts are extracted from the release bundle by the ignored test `extract_facts`,
//! which `just datastar-extract <version>` runs on a downloaded bundle. The repository
//! holds no Datastar code.
//!
//! Modifiers are not compared by machine (the minified code shares helpers); the table's
//! module docs list per helper which plugins call it.

use std::{fs, path::PathBuf};

use base64::{Engine, prelude::BASE64_STANDARD};
use locksley_syntax::datastar::{
    DATASTAR, HARMLESS_PROPERTIES, KeyCase, KeyKind, KeyRule, ModifierParts, ModifierRole, Part,
    TagRule, ValueKind, ValueRule, converted_key, find, is_aria_state, lookup, property_name,
    split_name, value_kind,
};
use locksley_syntax::js::{BACKEND_ACTIONS, DATASTAR_HEADERS};
use sha2::{Digest, Sha384};

/// The path of the facts file.
fn facts_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/datastar.facts")
}

/// The facts of one Datastar release, as `extract_facts` writes them. One fact per line,
/// `#` starts a comment line:
///
/// - `version 1.0.5`: the release.
/// - `integrity sha384-<base64>`: the bundle's hash, as the attribute `integrity` of a
///   `script` has it. The example apps load the bundle with it.
/// - `plugin <name> key=<rule> value=<rule>`: an attribute plugin and its `requirement`
///   (`allowed` when the bundle gives none).
/// - `core <name>`: an attribute the core reads with `getAttribute`/`hasAttribute`.
/// - `modifier <attribute>__<modifier>`: a modifier the core reads (`ignore__self`).
/// - `filter <name>`: the attribute `on-signal-patch` reads as `${this.name}-filter`.
#[derive(Debug, Default, PartialEq, Eq)]
struct Facts {
    version: String,
    integrity: String,
    plugins: Vec<(String, (String, String))>,
    core: Vec<String>,
    modifiers: Vec<String>,
    filters: Vec<String>,
}

impl Facts {
    fn parse(text: &str) -> Self {
        let mut facts = Self::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (kind, rest) = line.split_once(' ').expect("a fact: `<kind> <value>`");
            match kind {
                "version" => facts.version = rest.to_owned(),
                "integrity" => facts.integrity = rest.to_owned(),
                "plugin" => {
                    let mut words = rest.split(' ');
                    let name = words.next().expect("a plugin name").to_owned();
                    let mut rule = |prefix: &str| {
                        words
                            .next()
                            .and_then(|word| word.strip_prefix(prefix))
                            .unwrap_or_else(|| panic!("`{prefix}<rule>` in `{line}`"))
                            .to_owned()
                    };
                    let key = rule("key=");
                    let value = rule("value=");
                    facts.plugins.push((name, (key, value)));
                }
                "core" => facts.core.push(rest.to_owned()),
                "modifier" => facts.modifiers.push(rest.to_owned()),
                "filter" => facts.filters.push(rest.to_owned()),
                other => panic!("unknown fact `{other}`"),
            }
        }
        facts
    }

    fn render(&self) -> String {
        let mut text = String::from(
            "# Facts of the Datastar release bundle, written by `just datastar-extract <version>`\n\
             # (the ignored test `extract_facts` in syntax/tests/datastar_table.rs).\n\
             # Do not edit by hand.\n",
        );
        text.push_str(&format!("version {}\n", self.version));
        text.push_str(&format!("integrity {}\n", self.integrity));
        for (name, (key, value)) in &self.plugins {
            text.push_str(&format!("plugin {name} key={key} value={value}\n"));
        }
        for name in &self.core {
            text.push_str(&format!("core {name}\n"));
        }
        for name in &self.modifiers {
            text.push_str(&format!("modifier {name}\n"));
        }
        for name in &self.filters {
            text.push_str(&format!("filter {name}\n"));
        }
        text
    }
}

/// The facts file. Panics when it is missing.
fn facts() -> Facts {
    let path = facts_path();
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read the Datastar facts {}: {e}", path.display()));
    Facts::parse(&text)
}

/// The requirement of a bundle plugin, as `(key, value)` (`"allowed"` when absent).
fn requirement(text: &str) -> (String, String) {
    let quoted = |text: &str| -> String {
        let text = text.trim_start().strip_prefix('"').expect("a quoted rule");
        text[..text.find('"').expect("a closing quote")].to_owned()
    };
    let Some(rest) = text.strip_prefix(",requirement:") else {
        return ("allowed".to_owned(), "allowed".to_owned());
    };
    if rest.starts_with('"') {
        let rule = quoted(rest);
        return (rule.clone(), rule);
    }
    let object = &rest[..rest.find('}').expect("a closing brace")];
    let field = |name: &str| {
        object.find(&format!("{name}:")).map_or_else(
            || "allowed".to_owned(),
            |at| quoted(&object[at + name.len() + 1..]),
        )
    };
    (field("key"), field("value"))
}

/// Reads the facts from a minified Datastar release bundle (`bundles/datastar.js`).
fn extract(bundle: &str) -> Facts {
    let version = bundle
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("// Datastar v"))
        .expect("the bundle starts with `// Datastar v<version>`")
        .trim()
        .to_owned();

    let integrity = format!("sha384-{}", BASE64_STANDARD.encode(Sha384::digest(bundle)));

    // Attribute plugins are registered with `h({name:"x",..})`; actions and watchers
    // with other functions.
    let marker = "h({name:\"";
    let mut plugins = Vec::new();
    let mut rest = bundle;
    while let Some(at) = rest.find(marker) {
        rest = &rest[at + marker.len()..];
        let name_end = rest.find('"').expect("a closing quote");
        let name = rest[..name_end].to_owned();
        plugins.push((name, requirement(&rest[name_end + 1..])));
    }

    // The core names its own attributes with a helper `X=e=>`data-${e}``; every
    // `X("name")` call is an attribute it reads with `getAttribute`/`hasAttribute`.
    let helper_def = "=e=>`data-${e}`";
    let def_at = bundle.find(helper_def).expect("the `data-` name helper");
    let helper_start = bundle[..def_at]
        .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$'))
        .map_or(0, |at| at + 1);
    let helper = &bundle[helper_start..def_at];
    let call = format!("{helper}(\"");
    let mut core = Vec::new();
    let mut rest = bundle;
    while let Some(at) = rest.find(&call) {
        let before = rest[..at].chars().next_back();
        rest = &rest[at + call.len()..];
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$') {
            continue;
        }
        let name = &rest[..rest.find('"').expect("a closing quote")];
        if !core.iter().any(|known| known == name) {
            core.push(name.to_owned());
        }
    }

    // `ignore` also reads `data-ignore__self` (`${..}__self`).
    let modifiers = if bundle.contains("__self`") {
        vec!["ignore__self".to_owned()]
    } else {
        Vec::new()
    };
    // `on-signal-patch` reads `${this.name}-filter` with the helper.
    let filters = if bundle.contains(&format!("{helper}(`${{this.name}}-filter`)")) {
        vec!["on-signal-patch-filter".to_owned()]
    } else {
        Vec::new()
    };

    Facts {
        version,
        integrity,
        plugins,
        core,
        modifiers,
        filters,
    }
}

/// `just datastar-source` fetches the bundle, so CI has none and compares nothing.
#[test]
fn facts_are_those_of_the_fetched_bundle() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.datastar/bundles/datastar.js");
    let Ok(bundle) = fs::read_to_string(path) else {
        return;
    };
    assert_eq!(
        extract(&bundle),
        facts(),
        "`.datastar/` and `datastar.facts` differ: `just datastar-source` fetches the \
         release of `datastar_commit` (justfile), `just datastar-extract <version>` writes \
         the facts of a release"
    );
}

/// Writes `tests/data/datastar.facts` from the bundle at `$DATASTAR_BUNDLE`. Run by
/// `just datastar-extract <version>`, which downloads the bundle.
#[test]
#[ignore = "writes the facts file; run by `just datastar-extract <version>`"]
fn extract_facts() {
    let bundle_path = std::env::var("DATASTAR_BUNDLE")
        .expect("DATASTAR_BUNDLE names the Datastar bundle to extract from");
    let bundle = fs::read_to_string(&bundle_path)
        .unwrap_or_else(|e| panic!("cannot read the Datastar bundle {bundle_path}: {e}"));
    let facts = extract(&bundle);
    let path = facts_path();
    fs::write(&path, facts.render())
        .unwrap_or_else(|e| panic!("cannot write {}: {e}", path.display()));
    assert_eq!(Facts::parse(&facts.render()), facts, "the facts round-trip");
    // The options `locksley::js::backend` writes: the names the bundle's backend actions
    // destructure, and the words they compare with.
    for text in [
        "contentType:",
        "filterSignals:{include:",
        "===\"form\"",
        "===\"error\"",
        "===\"always\"",
        "===\"never\"",
        "===\"cleanup\"",
        "payload:",
        "openWhenHidden:",
        "retryInterval:",
        "retryScaler:",
        "retryMaxWait:",
        "retryMaxCount:",
    ] {
        assert!(
            bundle.contains(text) || bundle.contains(&text.replace("===", "!==")),
            "`{text}` is not in the bundle: its backend actions take other options"
        );
    }
    // `locksley::js::Options::new` relies on the default `exclude`, which drops local signals.
    let (_, filter) = bundle.split_once("filterSignals:{").unwrap_or_default();
    assert!(
        filter
            .split('}')
            .next()
            .is_some_and(|names| names.ends_with(r"=/(^|\.)_/")),
        "the bundle has another default `exclude`"
    );
    // What `locksley::js::filter` relies on: a filter is JSON, its strings lose a `/` at each
    // end, and nothing is excluded by default.
    let excludes_nothing = bundle.split("exclude:").any(|rest| {
        rest.split('}')
            .next()
            .is_some_and(|value| value.ends_with("=/(?!)/"))
    });
    assert!(
        excludes_nothing
            && bundle.contains(r#".replace(/^\/|\/$/g,"")"#)
            && bundle.contains(":JSON.parse(e)}catch{"),
        "the bundle reads the filters of signals in another way"
    );
    // The bundle has other `selector`s and `headers`: these stand before `contentType`.
    let (before, _) = bundle.split_once("contentType:").unwrap_or_default();
    assert!(
        before
            .rsplit('{')
            .next()
            .is_some_and(|names| names.starts_with("selector:") && names.contains(",headers:")),
        "the backend actions of the bundle do not take `selector` and `headers`"
    );
    // The backend actions are made by calls such as `f("get","GET",..)`.
    let mut actions: Vec<&str> = bundle
        .split("(\"")
        .filter_map(|call| {
            let (name, rest) = call.split_once("\",\"")?;
            let (method, _) = rest.split_once('"')?;
            (!name.is_empty() && name.to_ascii_uppercase() == method).then_some(name)
        })
        .collect();
    let mut known = BACKEND_ACTIONS.to_vec();
    actions.sort_unstable();
    known.sort_unstable();
    assert_eq!(actions, known, "the bundle has other backend actions");
    let lower = bundle.to_ascii_lowercase();
    for header in DATASTAR_HEADERS {
        let name = header.to_ascii_lowercase();
        // `{accept:"..","datastar-request":..}` and `headers["content-type"]=..`.
        let set = [
            format!("{{{name}:\""),
            format!("\"{name}\":"),
            format!("[\"{name}\"]="),
        ];
        assert!(
            set.iter().any(|set| lower.contains(set)),
            "the bundle does not set the header `{header}`"
        );
    }
    // `auto` is not written, so it has to be the bundle's default. (`disabled` of
    // `requestCancellation` is only in the type `FetchArgs` of the source.)
    for option in ["retry:", "requestCancellation:"] {
        assert!(
            bundle
                .split(option)
                .skip(1)
                .filter_map(|rest| rest.split(',').next())
                .any(|default| default.ends_with("=\"auto\"")),
            "`auto` is not the default of `{option}` in the bundle"
        );
    }
}

#[test]
fn table_matches_the_bundle() {
    let facts = facts();
    assert_eq!(
        DATASTAR.version, facts.version,
        "the table and the facts name different Datastar versions"
    );
    let plugins = facts.plugins;
    assert!(plugins.len() >= 17, "too few bundle plugins: {plugins:?}");

    // `on-signal-patch-filter` is read by `on-signal-patch` with `getAttribute`.
    assert!(
        facts.filters.iter().any(|f| f == "on-signal-patch-filter"),
        "no `on-signal-patch-filter` in the facts"
    );
    // The core attributes, read with `hasAttribute`/`getAttribute`.
    for core in ["ignore", "ignore-morph", "preserve-attr", "nonce"] {
        assert!(
            facts.core.iter().any(|c| c == core),
            "core attribute `{core}` not in the facts"
        );
    }
    assert!(
        facts.modifiers.iter().any(|m| m == "ignore__self"),
        "`ignore__self` not in the facts"
    );

    let key_rule = |rule: &str| match rule {
        "must" => KeyRule::Required,
        "denied" => KeyRule::Denied,
        "allowed" | "exclusive" => KeyRule::Optional,
        other => panic!("unknown key requirement {other}"),
    };
    let value_rule = |rule: &str| match rule {
        "must" => ValueRule::Required,
        "denied" => ValueRule::Denied,
        "exclusive" => ValueRule::Exclusive,
        "allowed" => ValueRule::Optional,
        other => panic!("unknown value requirement {other}"),
    };
    let mut covered: Vec<&str> = Vec::new();
    for (name, (key, value)) in &plugins {
        let spec = find(&DATASTAR, name).unwrap_or_else(|| panic!("`{name}` not in the table"));
        assert_eq!(spec.key, key_rule(key), "key rule of `{name}`");
        // The table's one deliberate override (module docs): `signals` has no
        // requirement in the bundle, but a value is required.
        let expected = if name == "signals" {
            assert_eq!(
                value, "allowed",
                "the bundle's `signals` requirement changed"
            );
            ValueRule::Required
        } else {
            value_rule(value)
        };
        assert_eq!(spec.value, expected, "value rule of `{name}`");
        covered.push(spec.name);
    }
    // The core attributes and `on-signal-patch-filter`: no key, value as the core reads it.
    for (name, value) in [
        ("ignore", ValueRule::Denied),
        ("ignore-morph", ValueRule::Denied),
        ("preserve-attr", ValueRule::Required),
        ("nonce", ValueRule::Required),
        ("on-signal-patch-filter", ValueRule::Required),
    ] {
        let spec = find(&DATASTAR, name).unwrap_or_else(|| panic!("`{name}` not in the table"));
        assert_eq!(spec.key, KeyRule::Denied, "key rule of `{name}`");
        assert_eq!(spec.value, value, "value rule of `{name}`");
        covered.push(name);
    }
    covered.sort_unstable();
    let table: Vec<&str> = DATASTAR.attributes.iter().map(|a| a.name).collect();
    assert_eq!(
        covered, table,
        "the table has attributes the bundle does not"
    );
}

#[test]
fn names_are_sorted_and_unique() {
    let names: Vec<&str> = DATASTAR.attributes.iter().map(|a| a.name).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(names, sorted);
    for attribute in DATASTAR.attributes {
        let mut modifiers: Vec<&str> = attribute.modifiers.iter().map(|m| m.name).collect();
        modifiers.sort_unstable();
        let count = modifiers.len();
        modifiers.dedup();
        assert_eq!(
            modifiers.len(),
            count,
            "repeated modifier in `{}`",
            attribute.name
        );
    }
}

#[test]
fn default_key_conversion() {
    for attribute in DATASTAR.attributes {
        let expected = match attribute.name {
            "on" | "class" => Some(KeyCase::Kebab),
            "bind" | "computed" | "indicator" | "ref" | "signals" => Some(KeyCase::Camel),
            _ => None,
        };
        assert_eq!(attribute.default_case, expected, "{}", attribute.name);
        assert_eq!(
            attribute.default_case.is_some(),
            attribute.modifier("case").is_some(),
            "{}",
            attribute.name
        );
    }
}

#[test]
fn modifier_tag_rules() {
    for attribute in DATASTAR.attributes {
        for modifier in attribute.modifiers {
            match (modifier.name, &modifier.tags) {
                ("delay", TagRule::Time { flags }) => assert!(flags.is_empty()),
                ("debounce", TagRule::Time { flags }) => {
                    assert_eq!(*flags, ["leading", "notrailing"]);
                }
                ("throttle", TagRule::Time { flags }) => {
                    assert_eq!(*flags, ["noleading", "trailing"]);
                }
                ("duration", TagRule::Time { flags }) => assert_eq!(*flags, ["leading"]),
                ("threshold", TagRule::Number { max, .. }) => assert_eq!(*max, 100),
                ("case", TagRule::OneOf(options)) => {
                    assert_eq!(*options, ["camel", "kebab", "snake", "pascal"]);
                }
                ("prop", TagRule::Name) | ("event", TagRule::Names) => {}
                (
                    "once" | "passive" | "capture" | "window" | "document" | "outside" | "prevent"
                    | "stop" | "viewtransition" | "half" | "full" | "exit" | "self" | "terse"
                    | "ifmissing",
                    TagRule::None,
                ) => {}
                (name, rule) => panic!("unexpected modifier `{name}` ({rule:?})"),
            }
        }
        // Attributes without a key have no `__case` (it converts the key).
        if attribute.key == KeyRule::Denied {
            assert!(attribute.modifier("case").is_none(), "{}", attribute.name);
        }
    }
}

fn part(text: &str, start: usize) -> Part<'_> {
    Part {
        text,
        range: start..start + text.len(),
    }
}

#[test]
fn split_and_lookup() {
    let name = "data-on:input__debounce.300ms.leading__once";
    let parts = split_name(&DATASTAR, name).expect("a data- name");
    assert_eq!(parts.plugin, part("on", 5));
    assert_eq!(parts.key, Some(part("input", 8)));
    assert_eq!(
        parts.modifiers,
        [
            ModifierParts {
                name: part("debounce", 15),
                tags: vec![part("300ms", 24), part("leading", 30)],
                range: 13..37,
            },
            ModifierParts {
                name: part("once", 39),
                tags: Vec::new(),
                range: 37..43,
            },
        ]
    );
    assert_eq!(&name[13..37], "__debounce.300ms.leading");

    let parts = split_name(&DATASTAR, "data-on-intersect").expect("a data- name");
    assert_eq!(parts.plugin, part("on-intersect", 5));
    assert_eq!(parts.key, None);
    assert!(parts.modifiers.is_empty());

    // The key is everything after the first `:`; an empty one is no key.
    let parts = split_name(&DATASTAR, "data-attr:a:b").expect("a data- name");
    assert_eq!(parts.key, Some(part("a:b", 10)));
    assert_eq!(split_name(&DATASTAR, "data-on:").expect("a name").key, None);

    assert!(split_name(&DATASTAR, "aria-label").is_none());
    assert!(split_name(&DATASTAR, "DATA-show").is_none());

    let found = lookup(&DATASTAR, "data-show__once").expect("a data- name");
    assert_eq!(found.spec.map(|spec| spec.name), Some("show"));
    assert!(
        lookup(&DATASTAR, "data-txt")
            .expect("a data- name")
            .spec
            .is_none()
    );
}

#[test]
fn value_kinds() {
    for (name, kind) in [
        ("data-on:click", ValueKind::Statement),
        ("data-on-intersect", ValueKind::Statement),
        ("data-on-interval", ValueKind::Statement),
        ("data-on-signal-patch", ValueKind::Statement),
        ("data-init", ValueKind::Statement),
        ("data-effect", ValueKind::Statement),
        ("data-show", ValueKind::Condition),
        ("data-class:open", ValueKind::Condition),
        ("data-class", ValueKind::Expression),
        ("data-text", ValueKind::Text),
        ("data-style:color", ValueKind::Text),
        ("data-style", ValueKind::Expression),
        ("data-attr:title", ValueKind::Value),
        ("data-attr", ValueKind::Expression),
        ("data-computed:total", ValueKind::Value),
        ("data-computed", ValueKind::Expression),
        ("data-signals:open__ifmissing", ValueKind::Value),
        ("data-json-signals", ValueKind::Filter),
        ("data-on-signal-patch-filter", ValueKind::Filter),
    ] {
        assert_eq!(value_kind(&DATASTAR, name), Some(kind), "{name}");
    }
    assert_eq!(
        value_kind(&DATASTAR, "data-bind"),
        Some(ValueKind::SignalName)
    );
    assert_eq!(
        value_kind(&DATASTAR, "data-signals"),
        Some(ValueKind::Signals)
    );
    assert!(is_aria_state(&DATASTAR, "data-attr:aria-expanded"));
    assert!(is_aria_state(&DATASTAR, "data-attr:aria-pressed"));
    assert!(!is_aria_state(&DATASTAR, "data-attr:aria-label"));
    assert!(!is_aria_state(&DATASTAR, "data-attr:title"));
    assert!(!is_aria_state(&DATASTAR, "data-show"));
    assert_eq!(value_kind(&DATASTAR, "data-nonce"), Some(ValueKind::Nonce));
    assert_eq!(
        value_kind(&DATASTAR, "data-preserve-attr"),
        Some(ValueKind::AttributeNames)
    );
    assert_eq!(value_kind(&DATASTAR, "data-ignore"), None);
    assert_eq!(value_kind(&DATASTAR, "data-txt"), None);
    assert_eq!(value_kind(&DATASTAR, "title"), None);
}

#[test]
fn key_kinds_and_modifier_roles() {
    for attribute in DATASTAR.attributes {
        let expected = match attribute.name {
            "on" => KeyKind::Event,
            "style" => KeyKind::CssProperty,
            "attr" => KeyKind::AttributeName,
            "class" => KeyKind::Class,
            "bind" | "computed" | "indicator" | "ref" | "signals" => KeyKind::Signal,
            _ => KeyKind::None,
        };
        assert_eq!(attribute.key_kind, expected, "{}", attribute.name);
        assert_eq!(
            attribute.key_kind == KeyKind::None,
            attribute.key_example.is_empty(),
            "{}",
            attribute.name
        );
        for modifier in attribute.modifiers {
            let role_ok = match (modifier.name, &modifier.role) {
                ("case", ModifierRole::KeyCase(tags)) => {
                    tags.as_written == "kebab" && tags.camel == "camel" && tags.pascal == "pascal"
                }
                ("prop", ModifierRole::PropertyName(names)) => names.allowed == HARMLESS_PROPERTIES,
                (name, ModifierRole::Plain) => name != "case" && name != "prop",
                _ => false,
            };
            assert!(role_ok, "{}: {}", attribute.name, modifier.name);
        }
    }
}

/// The expected names are the output of the bundle's `Nt`.
#[test]
fn property_names_convert_like_the_bundle() {
    for (tag, property) in [
        ("href", "href"),
        ("form-action", "formAction"),
        ("inner-h-t-m-l", "innerHTML"),
        ("value-as-number", "valueAsNumber"),
        ("innerhtml", "innerhtml"),
        ("val-ue", "valUe"),
        ("value-", "value-"),
        ("-value", "Value"),
        ("a--b", "a-b"),
        ("a-1", "a1"),
        ("x2y", "x2Y"),
        ("va1ue", "va1Ue"),
    ] {
        assert_eq!(property_name(tag), property, "{tag}");
    }
}

#[test]
fn harmless_properties_hold_no_code_or_url() {
    for property in [
        "href",
        "src",
        "srcset",
        "sizes",
        "srcdoc",
        "srcObject",
        "action",
        "formAction",
        "data",
        "cite",
        "background",
        "longDesc",
        "poster",
        "ping",
        "innerHTML",
        "outerHTML",
        "text",
        "textContent",
        "innerText",
        "outerText",
        "style",
        "cssText",
        "media",
        "target",
        "formTarget",
        "method",
        "formMethod",
        "enctype",
        "formEnctype",
        "dirName",
        "id",
        "name",
        "className",
        "classList",
        "htmlFor",
        "headers",
        "slot",
        "nonce",
        "type",
        "rel",
        "sandbox",
        "allow",
        "csp",
        "crossOrigin",
        "referrerPolicy",
        "integrity",
        "content",
        "httpEquiv",
        "pattern",
        "autocomplete",
        "contentEditable",
    ] {
        assert!(!HARMLESS_PROPERTIES.contains(&property), "{property}");
    }
}

/// The book's table lists the allowed properties, in the same order.
#[test]
fn the_book_lists_the_harmless_properties() {
    let chapter = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../book/src/reference/datastar.md"),
    )
    .expect("the Datastar chapter");
    let (_, section) = chapter
        .split_once("\n## Properties `data-bind` may set\n")
        .expect("the section on properties");
    let section = section.split("\n## ").next().unwrap_or_default();
    // The odd pieces between backticks are the code spans; the header names `__prop.`.
    let listed: Vec<String> = section
        .lines()
        .filter(|line| line.starts_with('|') && !line.contains("`__prop.`"))
        .filter_map(|line| line.split('|').nth(2))
        .flat_map(|cell| cell.split('`').skip(1).step_by(2))
        .map(property_name)
        .collect();
    assert_eq!(listed, HARMLESS_PROPERTIES);
}

/// The generic checker (`src/check/table.rs`) names no Datastar attribute, modifier or
/// tag outside comments: those facts live in the table.
#[test]
fn the_checker_holds_no_datastar_names() {
    let source =
        fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/check/table.rs"))
            .expect("the checker source");
    let code: Vec<&str> = source
        .lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect();
    let code = code.join("\n");
    let mut needles: Vec<String> = Vec::new();
    for attribute in DATASTAR.attributes {
        needles.push(format!("\"{}\"", attribute.name));
        needles.push(format!("`data-{}", attribute.name));
        for modifier in attribute.modifiers {
            needles.push(format!("\"{}\"", modifier.name));
            needles.push(format!("__{}", modifier.name));
            let tags: &[&str] = match &modifier.tags {
                TagRule::Time { flags } => flags,
                TagRule::OneOf(options) => options,
                _ => &[],
            };
            for tag in tags {
                needles.push(format!("\"{tag}\""));
                needles.push(format!(".{tag}`"));
            }
        }
    }
    // The family's name and the help texts that are facts about it come from the table.
    needles.push(DATASTAR.family.to_owned());
    for attribute in DATASTAR.attributes {
        for modifier in attribute.modifiers {
            if let TagRule::Number {
                meaning, example, ..
            } = &modifier.tags
            {
                needles.push((*meaning).to_owned());
                needles.push(format!(".{example}`"));
            }
        }
    }
    for needle in needles {
        assert!(
            !code.contains(&needle),
            "src/check/table.rs contains {needle}"
        );
    }
}

#[test]
fn keys_are_converted_as_the_bundle_does() {
    for (name, expected) in [
        ("data-signals:my-key", Some("myKey")),
        ("data-signals:my_key", Some("my_key")),
        ("data-signals:my-key-2__ifmissing", Some("myKey-2")),
        ("data-bind:my-key__case.kebab", Some("my-key")),
        ("data-ref:my-key__case.snake", Some("my_key")),
        ("data-computed:my-key__case.pascal", Some("MyKey")),
        ("data-class:is-open", Some("is-open")),
        ("data-class:is-open__case.camel", Some("isOpen")),
        ("data-style:font-size", Some("font-size")),
        ("data-signals", None),
        ("data-custom:my-key", None),
    ] {
        let found = lookup(&DATASTAR, name).expect("a data- name");
        assert_eq!(converted_key(&found).as_deref(), expected, "{name}");
    }
}
