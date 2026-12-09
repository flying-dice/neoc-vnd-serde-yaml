//! `require("@serde_yaml")`: YAML text in and out, as a native neoc module over the `serde_yaml` crate. It is the
//! `vnd:serde_yaml` module of earlier neoc releases (the `_legacy` crate, recoverable from this repository's history)
//! with the same four functions and typed errors.
//!
//! | Function                   | Rust equivalent                               |
//! |----------------------------|-----------------------------------------------|
//! | `decode(reader)`           | `serde_yaml::from_slice` on all of the reader |
//! | `decode_string(text)`      | `serde_yaml::from_slice`                      |
//! | `encode(value)`            | `serde_yaml::to_string`                       |
//! | `encode_to(value, writer)` | `serde_yaml::to_string`, written out          |
//!
//! A document is read as plain data, as the linked module read it: through a `serde_json` tree, so a mapping is a
//! table with string keys (a number or boolean key is its text), an alias is a copy of what its anchor holds, a
//! timestamp is its text, and `.nan` and `.inf` are null. A tagged value (`!Tag x`), a key that is a sequence or a
//! mapping, and a text with several documents are refused. Mappings are written with their keys sorted.
//!
//! The API's rules:
//! - A YAML null is `serde_yaml.null` (an empty text is a null document), and `nil` and `serde_yaml.null` are both
//!   written `null`: a null member keeps its key.
//! - A failure is a typed error returned as `nil, err`: `DecodeError` (`syntax` with the line and column, `invalid`)
//!   and `EncodeError` (`unsupported`).
//! - What is not plain data (a function, a buffer anywhere inside, a table that contains itself or nests past 127
//!   levels, text that is not UTF-8, a sparse array, a key that is not a string or number) cannot be written:
//!   `unsupported`.
//! - `decode` and `encode_to` take a `std:io` `Reader` and `Writer` as `@neoc/io` hands them to a script, and any
//!   value with the same methods (`read_all()`, `write(data)`), such as a table of Luau functions. Their failures are
//!   `ReadError` and `WriteError`, which add `io` to the kinds above.
//! - A native module cannot yield: a reader or writer is called to completion before the function returns.

// What mlua-ir's macros imply for the module below: a script's value is read before the call, so a function takes it
// owned (`needless_pass_by_value`), and a module is named after what it exposes (`module_inception`).
#![allow(clippy::needless_pass_by_value, clippy::module_inception)]

use neoc_module::{mlua, mlua_ir};

mod stream;
mod text;

/// YAML text in and out for neoc, over the `serde_yaml` crate.
#[mlua_ir::module("serde_yaml")]
mod api {
    use super::stream::{Reader, Writer};
    use super::text;
    use super::{mlua, mlua_ir};
    use mlua::Lua;
    use mlua_ir::{Bytes, Live, LuaError};
    use neoc_module::serde::{self as bridge, Options};
    use serde::Serialize;

    mlua_ir::unknown_reason!(
        /// Why a decoded document has no declared shape.
        YamlText = "whatever the YAML text holds: its shape is the text's, not this API's"
    );
    mlua_ir::unknown_reason!(
        /// Why a value to encode has no declared shape.
        PlainData = "any plain data a script built (tables, strings, numbers, booleans, nil and serde_yaml.null): a YAML document holds whatever it is given"
    );

    /// Why a text is not a YAML document this module reads.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum DecodeError {
        /// The text breaks YAML's grammar at a place, or holds there what plain data cannot (a tagged value, a key
        /// that is a sequence or a mapping, an alias with no anchor, nesting past the parser's limit).
        #[error("line {line}, column {column}: {reason}")]
        Syntax {
            /// The line the parser stopped on, counting from 1.
            line: u32,
            /// The column, counting from 1.
            column: u32,
            /// What is wrong.
            reason: String,
        },
        /// The text as a whole is refused: it holds more than one document, say, or nests past 127 levels.
        #[error("{reason}")]
        Invalid {
            /// What is wrong.
            reason: String,
        },
    }

    /// Why a value cannot be written as YAML.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum EncodeError {
        /// The value holds something YAML has no form for here: a function, thread, buffer, vector or userdata, a
        /// sparse array, a key that is not a string or number, text that is not UTF-8, or nesting past 127 levels
        /// (a table that contains itself).
        #[error("{reason}")]
        Unsupported {
            /// What the encoder said.
            reason: String,
        },
    }

    /// Why a reader does not give a YAML document this module reads.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum ReadError {
        /// The reader failed, or did not give bytes.
        #[error("{reason}")]
        Io {
            /// What the reader said.
            reason: String,
        },
        /// The text breaks YAML's grammar at a place, or holds there what plain data cannot (a tagged value, a key
        /// that is a sequence or a mapping, an alias with no anchor, nesting past the parser's limit).
        #[error("line {line}, column {column}: {reason}")]
        Syntax {
            /// The line the parser stopped on, counting from 1.
            line: u32,
            /// The column, counting from 1.
            column: u32,
            /// What is wrong.
            reason: String,
        },
        /// The text as a whole is refused: it holds more than one document, say, or nests past 127 levels.
        #[error("{reason}")]
        Invalid {
            /// What is wrong.
            reason: String,
        },
    }

    /// Why a value was not written to a writer as YAML.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum WriteError {
        /// The writer failed, or did not report success.
        #[error("{reason}")]
        Io {
            /// What the writer said.
            reason: String,
        },
        /// The value holds something YAML has no form for here (see `EncodeError`).
        #[error("{reason}")]
        Unsupported {
            /// What the encoder said.
            reason: String,
        },
    }

    impl From<DecodeError> for ReadError {
        fn from(error: DecodeError) -> Self {
            match error {
                DecodeError::Syntax {
                    line,
                    column,
                    reason,
                } => ReadError::Syntax {
                    line,
                    column,
                    reason,
                },
                DecodeError::Invalid { reason } => ReadError::Invalid { reason },
            }
        }
    }

    impl From<EncodeError> for WriteError {
        fn from(error: EncodeError) -> Self {
            match error {
                EncodeError::Unsupported { reason } => WriteError::Unsupported { reason },
            }
        }
    }

    /// YAML null, as `decode_string` returns it and `encode` accepts it.
    #[allow(non_upper_case_globals)]
    pub const null: mlua_ir::Null = mlua_ir::Null;

    /// Read `reader` to its end with `read_all()` and parse what it gave as a YAML document, as `decode_string`
    /// does. The reader is a `std:io` `Reader` or any value with a `read_all()` that returns the bytes, or `nil` and
    /// an error.
    ///
    /// ```luau
    /// local reader = { read_all = function(_self) return "name: alice\n" end }
    /// local doc = assert(serde_yaml.decode(reader)) :: { name: string }
    /// assert(doc.name == "alice")
    /// ```
    pub fn decode(lua: &Lua, reader: Reader) -> mlua::Result<Result<Live<YamlText>, ReadError>> {
        match reader.read_all() {
            Err(reason) => Ok(Err(ReadError::Io { reason })),
            Ok(bytes) => decode_text(lua, &bytes).map(|decoded| decoded.map_err(ReadError::from)),
        }
    }

    /// Parse a YAML document as plain data: whatever the text holds. An empty text and `null` are
    /// `serde_yaml.null` (with no error).
    ///
    /// ```luau
    /// local doc = assert(serde_yaml.decode_string("name: alice\ntags: [a, b]\n"))
    /// local config = doc :: { name: string, tags: { string } } -- this script's own knowledge of its file
    /// assert(config.name == "alice" and config.tags[2] == "b")
    /// local _, err = serde_yaml.decode_string("key: [unclosed")
    /// assert(err ~= nil and err.kind == "syntax" and err.line == 2)
    /// ```
    pub fn decode_string(
        lua: &Lua,
        text: Bytes,
    ) -> mlua::Result<Result<Live<YamlText>, DecodeError>> {
        decode_text(lua, &text.0)
    }

    fn decode_text(lua: &Lua, text: &[u8]) -> mlua::Result<Result<Live<YamlText>, DecodeError>> {
        let tree = match yaml::from_slice::<sj::Value>(text) {
            Ok(tree) => tree,
            Err(error) => return Ok(Err(text::decode_error(&error))),
        };
        let pushed = bridge::decode(lua, &Options::JSON, |push| push.value(tree))?;
        Ok(pushed
            .map(Live::new)
            .map_err(|reason| DecodeError::Invalid { reason }))
    }

    /// Write plain data as a YAML document, its mapping keys sorted: a table without holes is a sequence, any other
    /// table a mapping, `nil` and `serde_yaml.null` are `null`. A number that is not finite is written `null`.
    ///
    /// ```luau
    /// assert(serde_yaml.encode({ name = "bob", tags = { "a", "b" } }) == "name: bob\ntags:\n- a\n- b\n")
    /// local _, err = serde_yaml.encode({ handler = print })
    /// assert(err ~= nil and err.kind == "unsupported")
    /// ```
    pub fn encode(lua: &Lua, value: Live<PlainData>) -> mlua::Result<Result<String, EncodeError>> {
        let written = bridge::encode(lua, value.value, &text::ENCODE, |slot| {
            text::write(&text::tree(slot)?)
        })?;
        Ok(written.map_err(|reason| EncodeError::Unsupported { reason }))
    }

    /// Write plain data to `writer` as a YAML document, as `encode` writes it, with one `write(data)` call. The
    /// writer is a `std:io` `Writer` or any value with a `write(data)` that returns `true`, or `nil` and an error.
    /// Nothing is written when the value cannot be encoded.
    ///
    /// ```luau
    /// local written = {}
    /// local writer = { write = function(_self, data) table.insert(written, data) return true end }
    /// assert(serde_yaml.encode_to({ ok = true }, writer))
    /// assert(table.concat(written) == "ok: true\n")
    /// ```
    pub fn encode_to(
        lua: &Lua,
        value: Live<PlainData>,
        writer: Writer,
    ) -> mlua::Result<Result<(), WriteError>> {
        match encode(lua, value)? {
            Err(error) => Ok(Err(error.into())),
            Ok(yaml) => Ok(writer
                .write(yaml)
                .map_err(|reason| WriteError::Io { reason })),
        }
    }
}

neoc_module::module!(serde_yaml, api);

#[cfg(all(test, not(feature = "module")))]
#[path = "lib_tests.rs"]
mod tests;
