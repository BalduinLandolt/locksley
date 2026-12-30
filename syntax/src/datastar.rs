//! The Datastar attribute table and the rules for Datastar attribute names.
//!
//! The rules as users see them:
//! <https://balduinlandolt.github.io/locksley/reference/datastar.html>.
//!
//! [`DATASTAR`] describes the attributes of Datastar 1.0.5
//! (<https://data-star.dev/reference/attributes>): their names, whether they take a key
//! and a value, the value trait a value goes through, and their modifiers with the tags
//! each modifier takes. It is the only place that lists Datastar names. The table type
//! ([`AttributeTable`]) is generic, so another attribute family can add a second table
//! with its own check option.
//!
//! A name is split like the bundle does (`Cn` in the minified file): after the prefix,
//! the text up to the first `__` is the plugin and its key (split at the first `:`), and
//! each further `__` starts a modifier whose tags follow after `.`:
//! `data-on:input__debounce.300ms.leading` is plugin `on`, key `input`, modifier
//! `debounce` with the tags `300ms` and `leading`.
//!
//! How the table was read from the bundle:
//!
//! - Key and value rules come from each plugin's `requirement` (`"must"` on both key and
//!   value, `"exclusive"`: a key or a value, `{key, value}`, absent: both allowed), plus
//!   the core attributes `ignore` (also `ignore__self`), `ignore-morph`, `preserve-attr`
//!   and `nonce`, which the core reads with `hasAttribute`/`getAttribute`. The bundle
//!   accepts only the key `filter` on `on-signal-patch`; the table accepts any key.
//!   `on-signal-patch-filter` is read by `on-signal-patch` with `getAttribute`.
//! - The values of `json-signals` and `on-signal-patch-filter` are filter objects that
//!   the bundle reads with `JSON.parse` (`he`), and evaluates as JavaScript if that fails,
//!   without the `$`/`@` rewriting of expressions: `Filter`.
//! - Value kinds: the attributes that run code (`on`, `on-*`, `init`, `effect`)
//!   take statements; `show`, and `class` with a key, a condition; `text`, and `style`
//!   with a key, text or a number; `attr`, `computed` and `signals` with a key any
//!   value. Without a key, `attr`, `class`, `style` and `computed` take an object, which
//!   `js!` cannot write: `Expression`.
//! - One deliberate override: `signals` has no `requirement` in the bundle (value
//!   allowed to be absent), but the table requires a value. Without one, `Ke` leaves
//!   `rx` unset, so `data-signals:open` calls `M([["open", undefined]])` and `V`
//!   deletes the signal (with `__ifmissing` it does nothing), and `data-signals` alone
//!   patches nothing. Neither is a useful template.
//! - Modifiers are what each plugin reads from `mods` (`.has("x")`, `.get("x")`), plus
//!   the shared helpers:
//!   - `case` (the key conversion `O(key, mods)`): `bind`, `class`, `computed`,
//!     `indicator`, `on`, `ref`, `signals`;
//!   - `delay`, `debounce`, `throttle` (`Se`): `on`, `on-intersect`, `on-signal-patch`
//!     (`init` reads `delay` itself);
//!   - `viewtransition` (`ie`): `init`, `on`, `on-intersect`, `on-interval`.
//! - Tags: a time is read by `se` from the first tag (`300ms`, `1s` or a number of
//!   milliseconds), and flags with `me` (`leading`, `notrailing`, `noleading`,
//!   `trailing`); `threshold` takes a number clamped to 0..100; `case` one of the
//!   conversions (`camel`, `snake`, `pascal`, and `kebab`, which leaves the key as is);
//!   `bind` reads one property name from `prop` (`[...a][0]`), of which the table allows
//!   only [`HARMLESS_PROPERTIES`], and a list of event names from `event`.
//!   The bundle splits tags at `.`, so `1.5s` cannot be written.
//!
//! `syntax/tests/datastar_table.rs` compares the key and value rules with the facts
//! extracted from the release bundle.

use std::ops::Range;

use crate::{js::JsMode, names};

/// A family of attributes the check pass knows.
#[derive(Debug)]
pub struct AttributeTable {
    /// The family, for messages: "Datastar".
    pub family: &'static str,
    /// The release of the family the table describes: "1.0.5".
    pub version: &'static str,
    /// The name prefix the table owns: "data-".
    pub prefix: &'static str,
    /// The Rust module holding the value traits, for messages: "locksley::datastar".
    pub traits: &'static str,
    /// The attributes, sorted by name.
    pub attributes: &'static [AttributeSpec],
}

/// One attribute of a table.
#[derive(Debug)]
pub struct AttributeSpec {
    /// The name after the prefix: "on", "on-intersect".
    pub name: &'static str,
    /// Whether the attribute takes a key.
    pub key: KeyRule,
    /// Whether the attribute takes a value.
    pub value: ValueRule,
    /// The value trait a written value goes through; `None` when the attribute takes no
    /// value.
    pub kind: Option<ValueKind>,
    /// A different kind when a key is present (`data-signals:x` takes an expression,
    /// `data-signals` a signals object).
    pub keyed_kind: Option<ValueKind>,
    /// What the key names, which decides the help for an uppercase key.
    pub key_kind: KeyKind,
    /// A key for examples in messages, of the `key_kind`: an event for `on`, a property
    /// for `style`. Empty where no message shows a key: attributes without a key, and
    /// `on-signal-patch` (the bundle accepts only the key `filter` and ignores it).
    pub key_example: &'static str,
    /// How the key is converted without a key-case modifier (`O(key, mods, default)` in
    /// the bundle): kebab (left as is) for `on` and `class`, camel for the others that
    /// take `__case`; `None` for attributes that do not convert their key.
    pub default_case: Option<KeyCase>,
    /// The modifiers the attribute reads.
    pub modifiers: &'static [ModifierSpec],
}

impl AttributeSpec {
    /// The value kind for a name with (`keyed`) or without a key.
    pub fn kind_for(&self, keyed: bool) -> Option<ValueKind> {
        if keyed {
            self.keyed_kind.or(self.kind)
        } else {
            self.kind
        }
    }

    /// The modifier called `name`.
    pub fn modifier(&self, name: &str) -> Option<&'static ModifierSpec> {
        self.modifiers.iter().find(|modifier| modifier.name == name)
    }

    /// The modifier that converts the key (`__case`) and its tags.
    pub fn case_modifier(&self) -> Option<(&'static ModifierSpec, &'static CaseTags)> {
        self.modifiers
            .iter()
            .find_map(|modifier| match &modifier.role {
                ModifierRole::KeyCase(tags) => Some((modifier, tags)),
                _ => None,
            })
    }
}

/// What an attribute's key names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    /// A DOM event name (`data-on:click`): case-sensitive, mostly lowercase.
    Event,
    /// A CSS property (`data-style:display`), used as written.
    CssProperty,
    /// An attribute name (`data-attr:title`), used as written.
    AttributeName,
    /// A class name (`data-class:active`).
    Class,
    /// A signal name (`data-signals:open`).
    Signal,
    /// No key, or one the bundle ignores.
    None,
}

/// What a modifier means beyond its tags, where the check needs to know.
#[derive(Debug)]
pub enum ModifierRole {
    /// Nothing beyond its tags.
    Plain,
    /// It converts the key (`__case`); the tags of the conversions.
    KeyCase(CaseTags),
    /// Its tag names a DOM property in kebab-case (see [`property_name`]); the properties
    /// it may name.
    PropertyName(PropertyNames),
}

/// The properties a property-name modifier may name.
#[derive(Debug)]
pub struct PropertyNames {
    /// The properties, in camelCase.
    pub allowed: &'static [&'static str],
    /// The page that lists them, for the help.
    pub docs: &'static str,
}

/// The tags of a key-case modifier the check suggests.
#[derive(Debug)]
pub struct CaseTags {
    /// Leaves the key as written (`kebab`).
    pub as_written: &'static str,
    /// To camelCase (`camel`).
    pub camel: &'static str,
    /// To PascalCase (`pascal`).
    pub pascal: &'static str,
}

/// The default conversion of a key (without `__case`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCase {
    /// Left as written (`data-on:my-event` listens to `my-event`).
    Kebab,
    /// Converted to camelCase (`data-signals:my-key` defines `myKey`).
    Camel,
}

/// Whether an attribute takes a key (`data-on:click`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRule {
    /// A key is needed (`data-on:click`).
    Required,
    /// A key may follow.
    Optional,
    /// No key (`data-show`).
    Denied,
}

/// Whether an attribute takes a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueRule {
    /// A value is needed (`data-show`).
    Required,
    /// A value may follow.
    Optional,
    /// A key or a value, not both and not neither (`data-bind:title`, `data-bind=(name)`).
    Exclusive,
    /// No value (`data-ignore`).
    Denied,
}

/// The kind of a value: which trait it goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    /// Code that runs: `data-on:*`, `data-on-*`, `data-init`, `data-effect`
    /// (`locksley::datastar::StatementValue`: a `js!` value of any kind).
    Statement,
    /// A condition: `data-show`, `data-class:*` (`ConditionValue`: a `Bool`).
    Condition,
    /// Text: `data-text`, `data-style:*` (`TextValue`: a `Str` or a `Num`).
    Text,
    /// Any value: `data-attr:*`, `data-computed:*`, `data-signals:*` (`AttrValue`).
    Value,
    /// Which signals: `data-json-signals`, `data-on-signal-patch-filter` (`FilterValue`: a
    /// `js!` filter).
    Filter,
    /// An object that `js!` cannot write (`locksley::datastar::Expression`).
    Expression,
    /// A bare signal name (`locksley::datastar::SignalName`).
    SignalName,
    /// A signals object (`locksley::datastar::Signals`).
    Signals,
    /// The CSP nonce: any value, but not a string literal.
    Nonce,
    /// Attribute names separated by spaces: any value, a string literal too.
    AttributeNames,
}

impl ValueKind {
    /// The trait a value of this kind must implement, if any.
    pub fn trait_name(self) -> Option<&'static str> {
        match self {
            Self::Statement => Some("StatementValue"),
            Self::Condition => Some("ConditionValue"),
            Self::Text => Some("TextValue"),
            Self::Value => Some("AttrValue"),
            Self::Filter => Some("FilterValue"),
            Self::Expression => Some("Expression"),
            Self::SignalName => Some("SignalName"),
            Self::Signals => Some("Signals"),
            Self::Nonce | Self::AttributeNames => None,
        }
    }

    /// Whether a value of this kind can be written as `js!{ .. }`.
    pub fn takes_js(self) -> bool {
        matches!(
            self,
            Self::Statement | Self::Condition | Self::Text | Self::Value | Self::Filter
        )
    }

    /// The mode of a `js!{ .. }` that is a value of this kind.
    pub fn js_mode(self) -> JsMode {
        match self {
            Self::Statement => JsMode::Statements,
            Self::Filter => JsMode::Filter,
            _ => JsMode::Value,
        }
    }

    /// The placeholder in examples: `js!{ .. }`, `(expr)`, `$name`, `(signals)`.
    pub fn placeholder(self) -> &'static str {
        match self {
            Self::Statement | Self::Condition | Self::Text | Self::Value => "js!{ .. }",
            Self::Filter => "js!{ include = [$name] }",
            Self::Expression => "(expr)",
            Self::SignalName => "$name",
            Self::Signals => "(signals)",
            Self::Nonce => "(nonce)",
            Self::AttributeNames => "(names)",
        }
    }
}

/// The ARIA states and properties whose value is the text `true` or `false`.
///
/// A `Bool` value of `data-attr:<name>` renders as `String(..)`, because Datastar removes
/// an attribute for `false` and leaves it empty for `true`.
pub const ARIA_BOOLEAN_STATES: &[&str] = &[
    "aria-atomic",
    "aria-busy",
    "aria-checked",
    "aria-disabled",
    "aria-expanded",
    "aria-hidden",
    "aria-invalid",
    "aria-modal",
    "aria-multiselectable",
    "aria-pressed",
    "aria-readonly",
    "aria-required",
    "aria-selected",
];

/// The DOM properties `data-bind` may set with `__prop`.
///
/// The bundle assigns the signal to the property unchecked. A property belongs here when any
/// value, on any element (also `script`, `iframe` and `link`), runs no code, injects no markup
/// or CSS, loads or navigates to no URL the value chooses, does not change where or how a form
/// is sent and weakens no security setting. `textContent` does not qualify: on a `script` it
/// is code. Ids, names and classes (`id`, `name`, `className`) are left out, and so are
/// doubtful properties (decision record 0011).
///
/// The list is meant to be complete: add a harmless property that is missing, here and in the
/// book's table.
pub const HARMLESS_PROPERTIES: &[&str] = &[
    // Values and states of form controls.
    "value",
    "valueAsNumber",
    "defaultValue",
    "checked",
    "defaultChecked",
    "indeterminate",
    "selected",
    "defaultSelected",
    "selectedIndex",
    "disabled",
    "readOnly",
    "required",
    // Limits, hints and layout of form controls.
    "min",
    "max",
    "step",
    "minLength",
    "maxLength",
    "multiple",
    "size",
    "rows",
    "cols",
    "wrap",
    "placeholder",
    "label",
    "accept",
    "noValidate",
    "formNoValidate",
    "alpha",
    "colorSpace",
    // Text selection.
    "selectionStart",
    "selectionEnd",
    "selectionDirection",
    // `progress` and `meter`.
    "low",
    "high",
    "optimum",
    // `details` and `dialog`.
    "open",
    "returnValue",
    "closedBy",
    // Media and `track`.
    "currentTime",
    "volume",
    "muted",
    "defaultMuted",
    "playbackRate",
    "defaultPlaybackRate",
    "preservesPitch",
    "autoplay",
    "controls",
    "loop",
    "playsInline",
    "preload",
    "controlsList",
    "disablePictureInPicture",
    "disableRemotePlayback",
    "kind",
    "srclang",
    "default",
    // Images, links and sizes.
    "alt",
    "width",
    "height",
    "loading",
    "decoding",
    "fetchPriority",
    "shape",
    "coords",
    "hreflang",
    // Tables, lists and `time`.
    "colSpan",
    "rowSpan",
    "span",
    "scope",
    "abbr",
    "start",
    "reversed",
    "dateTime",
    // Any element.
    "title",
    "lang",
    "dir",
    "translate",
    "hidden",
    "inert",
    "popover",
    "tabIndex",
    "accessKey",
    "autofocus",
    "draggable",
    "spellcheck",
    "inputMode",
    "enterKeyHint",
    "autocapitalize",
    "autocorrect",
    "writingSuggestions",
    "scrollTop",
    "scrollLeft",
    "headingOffset",
    "headingReset",
    // ARIA states and texts.
    "role",
    "ariaAtomic",
    "ariaAutoComplete",
    "ariaBrailleLabel",
    "ariaBrailleRoleDescription",
    "ariaBusy",
    "ariaChecked",
    "ariaColCount",
    "ariaColIndex",
    "ariaColIndexText",
    "ariaColSpan",
    "ariaCurrent",
    "ariaDescription",
    "ariaDisabled",
    "ariaExpanded",
    "ariaHasPopup",
    "ariaHidden",
    "ariaInvalid",
    "ariaKeyShortcuts",
    "ariaLabel",
    "ariaLevel",
    "ariaLive",
    "ariaModal",
    "ariaMultiLine",
    "ariaMultiSelectable",
    "ariaOrientation",
    "ariaPlaceholder",
    "ariaPosInSet",
    "ariaPressed",
    "ariaReadOnly",
    "ariaRelevant",
    "ariaRequired",
    "ariaRoleDescription",
    "ariaRowCount",
    "ariaRowIndex",
    "ariaRowIndexText",
    "ariaRowSpan",
    "ariaSelected",
    "ariaSetSize",
    "ariaSort",
    "ariaValueMax",
    "ariaValueMin",
    "ariaValueNow",
    "ariaValueText",
];

/// The property a `__prop` tag names: `value-as-number` is `valueAsNumber`.
///
/// Keep in sync with the bundle's `Nt` (which calls `ge`), for the characters a tag can have
/// (`[a-z0-9-]`): the character after a `-` and a letter after a digit become upper case.
pub fn property_name(tag: &str) -> String {
    let mut property = String::new();
    let mut chars = tag.chars();
    let mut after_digit = false;
    while let Some(c) = chars.next() {
        let next = if c == '-' { chars.next() } else { None };
        match next {
            Some(next) => property.push(next.to_ascii_uppercase()),
            None if after_digit => property.push(c.to_ascii_uppercase()),
            None => property.push(c),
        }
        after_digit = next.unwrap_or(c).is_ascii_digit();
    }
    property
}

/// Whether the attribute sets an HTML attribute named by its key (`data-attr:title`).
pub fn sets_attribute(spec: &AttributeSpec) -> bool {
    spec.name == "attr"
}

/// What a `data-attr:` key that is an error would set, and the help that points to the
/// right tool; `None` for any other key.
///
/// Event handler attributes and `srcdoc` set code, URL attributes a URL nothing checks.
pub fn unsafe_key(key: &str) -> Option<(&'static str, String)> {
    if let Some(event) = names::handler_event(key) {
        Some((
            "code",
            format!("handle the event with `data-on:{event}=js!{{ .. }}`"),
        ))
    } else if key.eq_ignore_ascii_case("srcdoc") {
        Some(("code", "render `srcdoc` on the server".to_owned()))
    } else if names::is_url_attribute(key) {
        Some((
            "an unchecked URL",
            format!("render the URL on the server, where its scheme is checked: `{key}=(url)`"),
        ))
    } else {
        None
    }
}

/// The key of `data-attr:<key>`, which is the HTML attribute it sets; `None` for any other
/// name.
pub fn attr_key<'a>(table: &AttributeTable, name: &'a str) -> Option<&'a str> {
    let Lookup { parts, spec } = lookup(table, name)?;
    spec.is_some_and(sets_attribute)
        .then_some(parts.key?)
        .map(|key| key.text)
}

/// Whether `name` is `data-attr:` with an [`unsafe_key`].
pub fn has_unsafe_key(table: &AttributeTable, name: &str) -> bool {
    attr_key(table, name).is_some_and(|key| unsafe_key(key).is_some())
}

/// Whether `name` is `data-attr:` with one of the [`ARIA_BOOLEAN_STATES`] as its key.
pub fn is_aria_state(table: &AttributeTable, name: &str) -> bool {
    attr_key(table, name).is_some_and(|key| ARIA_BOOLEAN_STATES.contains(&key))
}

/// A modifier and the tags it takes.
#[derive(Debug)]
pub struct ModifierSpec {
    /// The name after `__`.
    pub name: &'static str,
    /// The tags it takes.
    pub tags: TagRule,
    /// What it means beyond its tags.
    pub role: ModifierRole,
}

/// The tags a modifier takes after `.`.
#[derive(Debug)]
pub enum TagRule {
    /// No tags: `__once`.
    None,
    /// A time first (`300ms`, `1s`, `500`), then optional flags: `__debounce.300ms.leading`.
    Time {
        /// The flags allowed after the time.
        flags: &'static [&'static str],
    },
    /// One number from 0 to `max`: `__threshold.25`.
    Number {
        /// The largest number.
        max: u32,
        /// What the number means, for the help.
        meaning: &'static str,
        /// An example tag, for the help.
        example: &'static str,
    },
    /// Exactly one of these: `__case.camel`.
    OneOf(&'static [&'static str]),
    /// Exactly one lowercase name: `__prop.value` (the bundle reads only the first; the
    /// help says so).
    Name,
    /// One or more lowercase names: `__event.change.input`.
    Names,
}

const fn modifier(name: &'static str, tags: TagRule) -> ModifierSpec {
    ModifierSpec {
        name,
        tags,
        role: ModifierRole::Plain,
    }
}

const fn flag(name: &'static str) -> ModifierSpec {
    modifier(name, TagRule::None)
}

const CASE: ModifierSpec = ModifierSpec {
    name: "case",
    tags: TagRule::OneOf(&["camel", "kebab", "snake", "pascal"]),
    role: ModifierRole::KeyCase(CaseTags {
        as_written: "kebab",
        camel: "camel",
        pascal: "pascal",
    }),
};
const DELAY: ModifierSpec = modifier("delay", TagRule::Time { flags: &[] });
const DEBOUNCE: ModifierSpec = modifier(
    "debounce",
    TagRule::Time {
        flags: &["leading", "notrailing"],
    },
);
const THROTTLE: ModifierSpec = modifier(
    "throttle",
    TagRule::Time {
        flags: &["noleading", "trailing"],
    },
);
const VIEWTRANSITION: ModifierSpec = flag("viewtransition");
const ONCE: ModifierSpec = flag("once");

/// A row of the table. Keys: their rule, what they name, an example and the default
/// conversion.
#[expect(
    clippy::too_many_arguments,
    reason = "one argument per column keeps the table rows readable"
)]
const fn attribute(
    name: &'static str,
    key: KeyRule,
    key_kind: KeyKind,
    key_example: &'static str,
    default_case: Option<KeyCase>,
    value: ValueRule,
    kind: Option<ValueKind>,
    modifiers: &'static [ModifierSpec],
) -> AttributeSpec {
    AttributeSpec {
        name,
        key,
        value,
        kind,
        keyed_kind: None,
        key_kind,
        key_example,
        default_case,
        modifiers,
    }
}

/// An attribute without a key.
const fn keyless(
    name: &'static str,
    value: ValueRule,
    kind: Option<ValueKind>,
    modifiers: &'static [ModifierSpec],
) -> AttributeSpec {
    attribute(
        name,
        KeyRule::Denied,
        KeyKind::None,
        "",
        None,
        value,
        kind,
        modifiers,
    )
}

const EXPRESSION: Option<ValueKind> = Some(ValueKind::Expression);
const FILTER: Option<ValueKind> = Some(ValueKind::Filter);
const STATEMENT: Option<ValueKind> = Some(ValueKind::Statement);
const CONDITION: Option<ValueKind> = Some(ValueKind::Condition);
const TEXT: Option<ValueKind> = Some(ValueKind::Text);
const VALUE: Option<ValueKind> = Some(ValueKind::Value);
// The bundle converts the key (`O`) where `__case` is read: to camelCase unless the
// plugin passes "kebab" (`on`, `class`).
const CAMEL: Option<KeyCase> = Some(KeyCase::Camel);
const KEBAB: Option<KeyCase> = Some(KeyCase::Kebab);
const SIGNAL_NAME: Option<ValueKind> = Some(ValueKind::SignalName);

/// Datastar 1.0.5. See the module docs for how each row was read from the bundle.
pub const DATASTAR: AttributeTable = AttributeTable {
    family: "Datastar",
    version: "1.0.5",
    prefix: "data-",
    traits: "locksley::datastar",
    attributes: &[
        AttributeSpec {
            keyed_kind: VALUE,
            ..attribute(
                "attr",
                KeyRule::Optional,
                KeyKind::AttributeName,
                "title",
                None,
                ValueRule::Required,
                EXPRESSION,
                &[],
            )
        },
        attribute(
            "bind",
            KeyRule::Optional,
            KeyKind::Signal,
            "title",
            CAMEL,
            ValueRule::Exclusive,
            SIGNAL_NAME,
            &[
                CASE,
                ModifierSpec {
                    role: ModifierRole::PropertyName(PropertyNames {
                        allowed: HARMLESS_PROPERTIES,
                        docs: "https://balduinlandolt.github.io/locksley/reference/datastar.html\
                               #properties-data-bind-may-set",
                    }),
                    ..modifier("prop", TagRule::Name)
                },
                modifier("event", TagRule::Names),
            ],
        ),
        AttributeSpec {
            keyed_kind: CONDITION,
            ..attribute(
                "class",
                KeyRule::Optional,
                KeyKind::Class,
                "active",
                KEBAB,
                ValueRule::Required,
                EXPRESSION,
                &[CASE],
            )
        },
        AttributeSpec {
            keyed_kind: VALUE,
            ..attribute(
                "computed",
                KeyRule::Optional,
                KeyKind::Signal,
                "total",
                CAMEL,
                ValueRule::Required,
                EXPRESSION,
                &[CASE],
            )
        },
        keyless("effect", ValueRule::Required, STATEMENT, &[]),
        keyless("ignore", ValueRule::Denied, None, &[flag("self")]),
        keyless("ignore-morph", ValueRule::Denied, None, &[]),
        attribute(
            "indicator",
            KeyRule::Optional,
            KeyKind::Signal,
            "loading",
            CAMEL,
            ValueRule::Exclusive,
            SIGNAL_NAME,
            &[CASE],
        ),
        keyless(
            "init",
            ValueRule::Required,
            STATEMENT,
            &[DELAY, VIEWTRANSITION],
        ),
        keyless(
            "json-signals",
            ValueRule::Optional,
            FILTER,
            &[flag("terse")],
        ),
        keyless("nonce", ValueRule::Required, Some(ValueKind::Nonce), &[]),
        attribute(
            "on",
            KeyRule::Required,
            KeyKind::Event,
            "click",
            KEBAB,
            ValueRule::Required,
            STATEMENT,
            &[
                ONCE,
                flag("passive"),
                flag("capture"),
                CASE,
                DELAY,
                DEBOUNCE,
                THROTTLE,
                VIEWTRANSITION,
                flag("window"),
                flag("document"),
                flag("outside"),
                flag("prevent"),
                flag("stop"),
            ],
        ),
        keyless(
            "on-intersect",
            ValueRule::Required,
            STATEMENT,
            &[
                ONCE,
                flag("half"),
                flag("full"),
                modifier(
                    "threshold",
                    TagRule::Number {
                        max: 100,
                        meaning: "the percentage of the element in view",
                        example: "25",
                    },
                ),
                flag("exit"),
                DELAY,
                DEBOUNCE,
                THROTTLE,
                VIEWTRANSITION,
            ],
        ),
        keyless(
            "on-interval",
            ValueRule::Required,
            STATEMENT,
            &[
                modifier(
                    "duration",
                    TagRule::Time {
                        flags: &["leading"],
                    },
                ),
                VIEWTRANSITION,
            ],
        ),
        // The bundle accepts only the key `filter`, and ignores it.
        attribute(
            "on-signal-patch",
            KeyRule::Optional,
            KeyKind::None,
            "",
            None,
            ValueRule::Required,
            STATEMENT,
            &[DELAY, DEBOUNCE, THROTTLE],
        ),
        keyless("on-signal-patch-filter", ValueRule::Required, FILTER, &[]),
        keyless(
            "preserve-attr",
            ValueRule::Required,
            Some(ValueKind::AttributeNames),
            &[],
        ),
        attribute(
            "ref",
            KeyRule::Optional,
            KeyKind::Signal,
            "dialog",
            CAMEL,
            ValueRule::Exclusive,
            SIGNAL_NAME,
            &[CASE],
        ),
        keyless("show", ValueRule::Required, CONDITION, &[]),
        AttributeSpec {
            keyed_kind: VALUE,
            ..attribute(
                "signals",
                KeyRule::Optional,
                KeyKind::Signal,
                "open",
                CAMEL,
                // Required, not the bundle's absent requirement: see the module docs.
                ValueRule::Required,
                Some(ValueKind::Signals),
                &[CASE, flag("ifmissing")],
            )
        },
        AttributeSpec {
            keyed_kind: TEXT,
            ..attribute(
                "style",
                KeyRule::Optional,
                KeyKind::CssProperty,
                "display",
                None,
                ValueRule::Required,
                EXPRESSION,
                &[],
            )
        },
        keyless("text", ValueRule::Required, TEXT, &[]),
    ],
};

/// A part of a name and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part<'a> {
    /// The text of the part.
    pub text: &'a str,
    /// Its byte range in the whole name.
    pub range: Range<usize>,
}

/// A modifier as written: `__debounce.300ms.leading`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModifierParts<'a> {
    /// The name after `__`.
    pub name: Part<'a>,
    /// The tags after `.`.
    pub tags: Vec<Part<'a>>,
    /// From the `__` to the end of the last tag.
    pub range: Range<usize>,
}

/// A name split like the bundle does: plugin, key and modifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameParts<'a> {
    /// The text between the prefix and the first `:` or `__`.
    pub plugin: Part<'a>,
    /// The text after the first `:`; `None` when there is none or it is empty.
    pub key: Option<Part<'a>>,
    /// The byte offset of a `:` followed by nothing (`data-signals:__ifmissing`). The
    /// bundle splits with `/:(.+)/`, which does not match there, so the plugin becomes
    /// `signals:` and Datastar ignores the attribute; the check reports it.
    pub empty_key: Option<usize>,
    /// The modifiers, in order.
    pub modifiers: Vec<ModifierParts<'a>>,
}

impl NameParts<'_> {
    /// The modifiers called `name`.
    pub fn modifiers_named<'s>(
        &'s self,
        name: &'s str,
    ) -> impl Iterator<Item = &'s ModifierParts<'s>> {
        self.modifiers
            .iter()
            .filter(move |modifier| modifier.name.text == name)
    }
}

/// Splits `name` (the whole attribute name, `data-on:click__once`) into plugin, key and
/// modifiers. `None` when it does not start with the table's prefix (compared exactly).
pub fn split_name<'a>(table: &AttributeTable, name: &'a str) -> Option<NameParts<'a>> {
    let rest = name.strip_prefix(table.prefix)?;
    let base = table.prefix.len();
    let part = |start: usize, text: &'a str| Part {
        text,
        range: start..start + text.len(),
    };

    let mut pieces = rest.split("__");
    let head = pieces.next().unwrap_or_default();
    let (plugin, key, empty_key) = match head.split_once(':') {
        Some((plugin, "")) => (part(base, plugin), None, Some(base + plugin.len())),
        Some((plugin, key)) => (
            part(base, plugin),
            Some(part(base + plugin.len() + 1, key)),
            None,
        ),
        None => (part(base, head), None, None),
    };

    let mut modifiers = Vec::new();
    let mut offset = base + head.len();
    for piece in pieces {
        let start = offset;
        offset += 2;
        let mut tags = piece.split('.');
        let modifier_name = part(offset, tags.next().unwrap_or_default());
        let mut tag_offset = modifier_name.range.end;
        let tags: Vec<Part<'a>> = tags
            .map(|tag| {
                let tag_part = part(tag_offset + 1, tag);
                tag_offset = tag_part.range.end;
                tag_part
            })
            .collect();
        offset += piece.len();
        modifiers.push(ModifierParts {
            name: modifier_name,
            tags,
            range: start..offset,
        });
    }

    Some(NameParts {
        plugin,
        key,
        empty_key,
        modifiers,
    })
}

/// The attribute called `plugin` (the name after the prefix, without key).
pub fn find<'t>(table: &'t AttributeTable, plugin: &str) -> Option<&'t AttributeSpec> {
    table
        .attributes
        .iter()
        .find(|attribute| attribute.name == plugin)
}

/// A name split, with its attribute if the table has one.
#[derive(Debug)]
pub struct Lookup<'t, 'a> {
    /// The split name.
    pub parts: NameParts<'a>,
    /// The attribute; `None` for an unknown plugin.
    pub spec: Option<&'t AttributeSpec>,
}

/// Splits `name` and finds its attribute. `None` when the name does not start with the
/// table's prefix.
pub fn lookup<'t, 'a>(table: &'t AttributeTable, name: &'a str) -> Option<Lookup<'t, 'a>> {
    let parts = split_name(table, name)?;
    let spec = find(table, parts.plugin.text);
    Some(Lookup { parts, spec })
}

/// `my-key` -> `myKey` (camel) or `MyKey` (pascal), as the bundle's conversions do.
/// Like the bundle's `/-[a-z]/` replacement, only a `-` followed by a lowercase letter
/// is converted; other `-` stay.
pub(crate) fn convert_kebab(kebab: &str, pascal: bool) -> String {
    let mut out = String::new();
    let mut chars = kebab.chars().peekable();
    let mut first = true;
    while let Some(c) = chars.next() {
        if c == '-' && chars.peek().is_some_and(char::is_ascii_lowercase) {
            if let Some(next) = chars.next() {
                out.push(next.to_ascii_uppercase());
            }
        } else if first && pascal {
            out.push(c.to_ascii_uppercase());
        } else {
            out.push(c);
        }
        first = false;
    }
    out
}

/// The name that the key of a Datastar attribute stands for, after the conversion that its
/// `__case` or its default asks for: `data-signals:my-key` defines `myKey`. `None` without a
/// key.
pub fn converted_key(lookup: &Lookup<'_, '_>) -> Option<String> {
    let key = lookup.parts.key.as_ref()?.text;
    let spec = lookup.spec?;
    let Some((modifier, tags)) = spec.case_modifier() else {
        return Some(key.to_owned());
    };
    let written = lookup.parts.modifiers_named(modifier.name).next();
    let tag = match written.and_then(|modifier| modifier.tags.first()) {
        Some(tag) => tag.text,
        None if spec.default_case == Some(KeyCase::Camel) => tags.camel,
        None => tags.as_written,
    };
    Some(if tag == tags.camel {
        convert_kebab(key, false)
    } else if tag == tags.pascal {
        convert_kebab(key, true)
    } else if tag == "snake" {
        key.replace('-', "_")
    } else {
        key.to_owned()
    })
}

/// The kind of the value written for the attribute `name`, for code generation: `None`
/// for names the table does not know (they are check errors).
pub fn value_kind(table: &AttributeTable, name: &str) -> Option<ValueKind> {
    let Lookup { parts, spec } = lookup(table, name)?;
    spec?.kind_for(parts.key.is_some())
}

/// Whether `tag` is a time: digits with an optional `ms` or `s` suffix.
pub fn is_time(tag: &str) -> bool {
    let digits = tag
        .strip_suffix("ms")
        .or_else(|| tag.strip_suffix('s'))
        .unwrap_or(tag);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// The edit distance (Levenshtein) between `a` and `b`, by characters.
pub(crate) fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, a_char) in a.chars().enumerate() {
        let mut current = vec![i + 1];
        for (j, b_char) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(a_char != *b_char);
            current.push(substitution.min(previous[j + 1] + 1).min(current[j] + 1));
        }
        previous = current;
    }
    previous[b.len()]
}

/// The closest of `candidates` to `word`, if it is close enough to be a likely typo: an
/// edit distance of at most 2 and at most a third of the longer word (so `foo` does not
/// suggest `on`).
pub fn did_you_mean<'c>(
    word: &str,
    candidates: impl IntoIterator<Item = &'c str>,
) -> Option<&'c str> {
    candidates
        .into_iter()
        .map(|candidate| (edit_distance(word, candidate), candidate))
        .filter(|(distance, candidate)| {
            *distance > 0
                && *distance <= 2
                && *distance * 3 <= word.chars().count().max(candidate.chars().count())
        })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, candidate)| candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_distances() {
        assert_eq!(edit_distance("", ""), 0);
        assert_eq!(edit_distance("txt", "text"), 1);
        assert_eq!(edit_distance("debounse", "debounce"), 1);
        assert_eq!(edit_distance("foo", "on"), 2);
        assert_eq!(edit_distance("kitten", "sitting"), 3);
    }

    #[test]
    fn suggestions_are_close_names_only() {
        let names = DATASTAR.attributes.iter().map(|attribute| attribute.name);
        assert_eq!(did_you_mean("txt", names.clone()), Some("text"));
        assert_eq!(did_you_mean("foo", names.clone()), None);
        assert_eq!(did_you_mean("shw", names.clone()), Some("show"));
        assert_eq!(did_you_mean("text", names), None);
    }

    #[test]
    fn times() {
        for tag in ["300ms", "1s", "500", "0"] {
            assert!(is_time(tag), "{tag}");
        }
        for tag in ["", "ms", "s", "1.5s", "300px", "leading", "1_000ms"] {
            assert!(!is_time(tag), "{tag}");
        }
    }
}
