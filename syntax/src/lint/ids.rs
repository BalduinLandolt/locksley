//! `id_family_overlap`.

use std::collections::{HashSet, VecDeque};

use syn::{Type, spanned::Spanned};

use super::Finding;
use crate::ids::{Family, IdEntry, IdKind};

/// Lints the entries of one `ids!`.
pub fn lint_ids(entries: &[IdEntry]) -> Vec<Finding> {
    let families: Vec<(&IdEntry, Vec<Atom>)> = entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            IdKind::Family(family) => Some((entry, atoms(family)?)),
            IdKind::Fixed { .. } => None,
        })
        .collect();
    let mut findings = Vec::new();
    for (index, (entry, pattern)) in families.iter().enumerate() {
        let overlap = families[..index]
            .iter()
            .find_map(|(other, earlier)| Some((other, common(earlier, pattern)?)));
        if let Some((other, id)) = overlap {
            let start = entry.span.byte_range().start;
            let mut anchors = vec![start];
            anchors.extend(entry.docs.first().map(|doc| doc.span().byte_range().start));
            findings.push(
                Finding::new(
                    "id_family_overlap",
                    start..entry.end_span.byte_range().end,
                    format!(
                        "`{}` and `{}` can render the same id, such as `{id}`",
                        other.name, entry.name
                    ),
                )
                .help("give one of them another word: an id names one element of a page")
                .anchors(anchors),
            );
        }
    }
    findings
}

/// A piece of what a family renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Atom {
    Char(char),
    Unsigned,
    Signed,
    /// Any text but none.
    Key,
}

/// The pieces of a family; `None` with a hole of a type that is not known here (an alias).
fn atoms(family: &Family) -> Option<Vec<Atom>> {
    let mut atoms = Vec::new();
    for (index, piece) in family.pieces.iter().enumerate() {
        atoms.extend(piece.chars().map(Atom::Char));
        if let Some(ty) = family.holes.get(index) {
            atoms.push(hole(ty)?);
        }
    }
    Some(atoms)
}

fn hole(ty: &Type) -> Option<Atom> {
    match ty {
        Type::Reference(reference) => {
            matches!(hole_name(&reference.elem)?.as_str(), "str").then_some(Atom::Key)
        }
        _ => match hole_name(ty)?.as_str() {
            "i8" | "i16" | "i32" | "i64" | "isize" => Some(Atom::Signed),
            "u8" | "u16" | "u32" | "u64" | "usize" => Some(Atom::Unsigned),
            _ => None,
        },
    }
}

fn hole_name(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(path) => path.path.get_ident().map(ToString::to_string),
        _ => None,
    }
}

/// A place in a pattern: the piece, and how far into a hole.
type Place = (usize, Hole);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Hole {
    /// Before its first character.
    Start,
    /// After a `-`: a digit has to follow.
    Minus,
    /// It may end here or go on.
    Open,
    /// It ends here (a number that starts with `0` is `0`).
    Closed,
}

/// The places after reading `c` at `place`.
fn step(pattern: &[Atom], place: Place, c: char) -> Vec<Place> {
    let (index, hole) = place;
    // A hole that may end here lets the next piece read `c`.
    let mut places = match hole {
        Hole::Open | Hole::Closed => step(pattern, (index + 1, Hole::Start), c),
        Hole::Start | Hole::Minus => Vec::new(),
    };
    let next = match (pattern.get(index), hole) {
        (Some(Atom::Char(expected)), _) => (*expected == c).then_some((index + 1, Hole::Start)),
        (Some(Atom::Key), _) => Some((index, Hole::Open)),
        (Some(Atom::Signed), Hole::Start) if c == '-' => Some((index, Hole::Minus)),
        (Some(Atom::Signed | Atom::Unsigned), Hole::Start) if c == '0' => {
            Some((index, Hole::Closed))
        }
        (Some(Atom::Signed), Hole::Minus) if c == '0' => None,
        (Some(Atom::Signed | Atom::Unsigned), Hole::Start | Hole::Minus | Hole::Open)
            if c.is_ascii_digit() =>
        {
            Some((index, Hole::Open))
        }
        _ => None,
    };
    places.extend(next);
    places
}

/// Whether the pattern may end at `place`.
fn ends(pattern: &[Atom], (index, hole): Place) -> bool {
    index == pattern.len()
        || (index + 1 == pattern.len() && matches!(hole, Hole::Open | Hole::Closed))
}

/// The shortest id that both patterns render.
fn common(a: &[Atom], b: &[Atom]) -> Option<String> {
    // Enough to find any overlap: the literal characters, `0` and another digit, `-`, and a
    // letter for keys.
    let mut alphabet = vec!['1', '0', '-', 'a'];
    for atom in a.iter().chain(b) {
        if let Atom::Char(c) = atom
            && !alphabet.contains(c)
        {
            alphabet.push(*c);
        }
    }
    let start = ((0, Hole::Start), (0, Hole::Start));
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([(start, String::new())]);
    while let Some(((left, right), text)) = queue.pop_front() {
        if ends(a, left) && ends(b, right) {
            return Some(text);
        }
        for &c in &alphabet {
            let rights = step(b, right, c);
            for left in step(a, left, c) {
                for &right in &rights {
                    if seen.insert((left, right)) {
                        queue.push_back(((left, right), format!("{text}{c}")));
                    }
                }
            }
        }
    }
    None
}
