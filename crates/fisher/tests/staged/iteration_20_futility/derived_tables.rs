//! Compare the local tables with the retained tables and the protected successors.

use std::collections::{BTreeMap, BTreeSet};

const SUCCESSORS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../verification/expectations/iteration-20/futility-pruning/successors.tsv"
));

macro_rules! compare {
    ($edition:literal, $name:literal) => {
        $crate::derived_tables::compare!($edition, $name, None)
    };
    ($edition:literal, $name:literal, $additional:expr) => {
        $crate::derived_tables::check(
            concat!($edition, "/", $name),
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../verification/expectations/",
                $edition,
                "/",
                $name
            )),
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/staged/iteration_20_futility/",
                $name
            )),
            $additional,
        )
    };
}

pub(super) use compare;

struct Substitution<'a> {
    identity: &'a str,
    field: &'a str,
    retained: &'a str,
    successor: &'a str,
}

fn substitutions(file: &str) -> BTreeMap<usize, Vec<Substitution<'static>>> {
    let mut lines = SUCCESSORS.lines().filter(|line| !line.starts_with('#'));
    assert_eq!(
        lines.next(),
        Some("file\tline\trow\tfield\tretained\tsuccessor")
    );
    let mut changed: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for line in lines {
        let fields = fields(line);
        let [table, number, identity, field, retained, successor] = fields.as_slice() else {
            unreachable!("invalid protected successor: {line}");
        };
        if *table == file {
            changed
                .entry(
                    number.parse::<usize>().unwrap_or_else(|_| {
                        unreachable!("invalid source line for {file}: {number}")
                    }),
                )
                .or_default()
                .push(Substitution {
                    identity,
                    field,
                    retained,
                    successor,
                });
        }
    }
    changed
}

fn fields(line: &str) -> Vec<&str> {
    line.split('\t').collect()
}

fn terminated_fields(line: &str) -> Vec<&str> {
    fields(
        line.strip_suffix('\n')
            .unwrap_or_else(|| unreachable!("missing line ending")),
    )
}

fn header(table: &str) -> (usize, &str) {
    table
        .split_inclusive('\n')
        .enumerate()
        .find(|(_, line)| !line.starts_with('#'))
        .unwrap_or_else(|| unreachable!("missing protected table header"))
}

fn field_index(columns: &[&str], field: &str) -> usize {
    columns
        .iter()
        .position(|&known| known == field)
        .unwrap_or_else(|| unreachable!("unknown field {field}"))
}

fn replace_fields(
    file: &str,
    line: usize,
    retained: &str,
    columns: &[&str],
    keys: &[&str],
    changes: &[Substitution<'_>],
) -> String {
    let mut values = terminated_fields(retained);
    assert_eq!(values.len(), columns.len(), "{file}:{line}: field count");
    let identity = keys
        .iter()
        .map(|key| {
            *values
                .get(field_index(columns, key))
                .unwrap_or_else(|| unreachable!("{file}:{line}: missing identity field {key}"))
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut used = BTreeSet::new();
    for change in changes {
        assert_eq!(change.identity, identity, "{file}:{line}: record identity");
        assert!(used.insert(change.field), "{file}:{line}: duplicate field");
        let value = values
            .get_mut(field_index(columns, change.field))
            .unwrap_or_else(|| unreachable!("{file}:{line}: missing field {}", change.field));
        assert_eq!(*value, change.retained, "{file}:{line}: {}", change.field);
        assert_ne!(
            change.retained, change.successor,
            "{file}:{line}: unchanged field"
        );
        *value = change.successor;
    }
    values.join("\t") + "\n"
}

fn lay_over(
    file: &str,
    retained: &str,
    keys: &[&str],
    mut changes: BTreeMap<usize, Vec<Substitution<'_>>>,
) -> String {
    let (header_index, headings) = header(retained);
    let columns = terminated_fields(headings);
    let unique: BTreeSet<_> = columns.iter().collect();
    assert_eq!(unique.len(), columns.len(), "{file}: duplicate columns");
    let mut expected = String::with_capacity(retained.len());
    for (index, original) in retained.split_inclusive('\n').enumerate() {
        let line = index + 1;
        if let Some(edits) = changes.remove(&line) {
            assert!(
                index > header_index,
                "{file}:{line}: successor targets the header or a comment"
            );
            expected.push_str(&replace_fields(
                file, line, original, &columns, keys, &edits,
            ));
        } else {
            expected.push_str(original);
        }
    }
    assert!(changes.is_empty(), "{file}: successors past the end");
    expected
}

fn append_nodes(expected: &mut String, retained: &str, additional: &str) {
    let (original_index, original_headings) = header(retained);
    let (additional_index, additional_headings) = header(additional);
    assert_eq!(original_headings, additional_headings, "nodes.tsv: columns");
    assert_eq!(retained.lines().skip(original_index + 1).count(), 42);
    let added = additional.split_inclusive('\n').skip(additional_index + 1);
    assert_eq!(added.clone().count(), 48, "nodes.tsv: added questions");
    expected.extend(added);
}

pub(super) fn check(file: &str, retained: &str, active: &[u8], additional: Option<&str>) {
    let (keys, line_count, field_count): (&[&str], _, _) = match file {
        "iteration-18/nodes.tsv" => (&["id", "node-limit"], 24, 220),
        "iteration-19/delivery.tsv" => (&["name"], 20, 82),
        "iteration-19/effects.tsv" => (&["id"], 166, 166),
        "iteration-19/moves.tsv" => (&["id", "place", "move"], 676, 676),
        "iteration-19/stops.tsv" => (&["id", "refused-play"], 51, 102),
        "iteration-19/unreadable.tsv" => (&["id", "tables"], 34, 34),
        _ => unreachable!("unexpected derived table {file}"),
    };
    assert_eq!(additional.is_some(), file == "iteration-18/nodes.tsv");
    let changes = substitutions(file);
    assert_eq!(changes.len(), line_count, "{file}: changed records");
    assert_eq!(
        changes.values().map(Vec::len).sum::<usize>(),
        field_count,
        "{file}: substituted fields"
    );
    let mut expected = lay_over(file, retained, keys, changes);
    if let Some(additional) = additional {
        append_nodes(&mut expected, retained, additional);
    }
    let difference = active
        .iter()
        .zip(expected.bytes())
        .position(|(&actual, wanted)| actual != wanted);
    assert!(
        difference.is_none() && active.len() == expected.len(),
        "{file}: active table differs from the protected inputs at byte {}",
        difference.unwrap_or_else(|| active.len().min(expected.len()))
    );
}
