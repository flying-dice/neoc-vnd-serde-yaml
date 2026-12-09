//! What the `serde_yaml` crate says, in the terms of the API: where a text stopped, and the tree a value is written
//! from.

use neoc_module::serde::{NonFinite, Options, Slot};
use serde::Serialize;

use crate::api::DecodeError;

/// How a value is written: JSON's rules (an empty table is `{}`, a number key is text), except that NaN and the
/// infinities become `null` as the linked module wrote them.
pub const ENCODE: Options = Options {
    non_finite: NonFinite::Allow,
    ..Options::JSON
};

/// The value in `slot` as a `serde_json` tree, whose objects are sorted maps: the text written from it has its keys in
/// order, as the linked module wrote them, whatever order the table is walked in.
pub fn tree(slot: &Slot) -> Result<sj::Value, String> {
    slot.serialize(sj::value::Serializer)
        .map_err(|error| error.to_string())
}

/// The YAML text of a tree.
pub fn write(tree: &sj::Value) -> Result<String, String> {
    yaml::to_string(tree).map_err(|error| error.to_string())
}

/// The error for what `serde_yaml` said about a text: where it stopped and why, or `invalid` when it names no place
/// (a text with several documents).
pub fn decode_error(error: &yaml::Error) -> DecodeError {
    let text = error.to_string();
    let Some(location) = error.location() else {
        return DecodeError::Invalid { reason: text };
    };
    let (line, column) = (wide(location.line()), wide(location.column()));
    // serde_yaml often ends its text with the place; the place is in the fields
    let reason = match text.strip_suffix(&format!(" at line {line} column {column}")) {
        Some(reason) => reason.to_owned(),
        None => text,
    };
    DecodeError::Syntax {
        line,
        column,
        reason,
    }
}

fn wide(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}
