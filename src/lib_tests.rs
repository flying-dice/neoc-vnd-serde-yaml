//! Unit tests of the API in lib.rs, run with Luau embedded (`cargo test --lib --no-default-features`); kept out of
//! lib.rs so that coverage measures the module, not its tests. `neoc_module::module!` adds the declarations and
//! doc-example tests. Most of them are the linked module's tests (`_legacy/src/lib.rs`), carried over to a native
//! module's plain data (where the linked one returned `nil` for a null, this returns `serde_yaml.null`).

use neoc_module::mlua::prelude::*;

/// A Lua state with the module as the global `serde_yaml`.
fn engine() -> Lua {
    let lua = neoc_module::testing::lua();
    lua.globals()
        .set("serde_yaml", crate::serde_yaml(&lua).unwrap())
        .unwrap();
    lua
}

/// What a script's code gives back, with the module as the global `serde_yaml`.
fn eval<T: FromLuaMulti>(code: &str) -> T {
    engine().load(code).eval().unwrap()
}

/// A script that must raise: the message it raised with.
fn raised(code: &str) -> String {
    engine()
        .load(code)
        .eval::<LuaValue>()
        .unwrap_err()
        .to_string()
}

#[test]
fn decodes_mappings_sequences_and_scalars() {
    let ok: bool = eval(
        r#"
        local doc, err = serde_yaml.decode_string("name: alice\nage: 30\nratio: 0.5\non: true\nnums: [1, 2, 3]\ndb:\n  host: localhost\njobs:\n  - id: 1\n  - id: 2\n")
        assert(err == nil)
        assert(doc.name == "alice" and doc.age == 30 and doc.ratio == 0.5 and doc.on == true)
        assert(#doc.nums == 3 and doc.nums[3] == 3 and doc.db.host == "localhost" and doc.jobs[2].id == 2)
        local list = assert(serde_yaml.decode_string("- a\n- b\n"))
        assert(list[1] == "a" and list[2] == "b")
        assert(serde_yaml.decode_string("hello\n") == "hello")
        assert(serde_yaml.decode_string("true\n") == true and serde_yaml.decode_string("42") == 42)
        assert(serde_yaml.decode_string(buffer.fromstring("a: 1")).a == 1)
        return true
        "#,
    );
    assert!(ok);
}

#[test]
fn null_is_the_sentinel_and_keeps_its_key() {
    let ok: bool = eval(
        r##"
        local null = serde_yaml.null
        local doc = assert(serde_yaml.decode_string("key: null\nother: ~\nkept: 1\nlist: [1, null, 3]\n"))
        assert(doc.key == null and doc.other == null and doc.kept == 1)
        assert(doc.list[1] == 1 and doc.list[2] == null and doc.list[3] == 3)
        for _, text in { "", "~", "null", "# only a comment\n" } do
            local value, err = serde_yaml.decode_string(text)
            assert(value == null and err == nil)
        end
        return true
        "##,
    );
    assert!(ok);
}

#[test]
fn yaml_specifics_are_flattened_to_plain_data() {
    let seen: Vec<String> = eval(
        r#"
        local doc = assert(serde_yaml.decode_string('1: one\ntrue: yes\nat: 2001-12-14t21:59:43.10-05:00\nhex: 0x10\nbase: &x [1]\ncopy: *x\nnan: .nan\ntext: |\n  two\n  lines\n'))
        assert(doc.nan == serde_yaml.null and doc.hex == 16)
        doc.copy[1] = 2
        assert(doc.base[1] == 1, "an alias is a copy")
        return { doc["1"], doc["true"], doc.at, doc.text }
        "#,
    );
    assert_eq!(
        seen,
        ["one", "yes", "2001-12-14t21:59:43.10-05:00", "two\nlines\n"]
    );
}

#[test]
fn invalid_yaml_is_a_typed_error() {
    let (kind, line, column, reason, text): (String, u32, u32, String, String) = eval(
        r#"
        local doc, err = serde_yaml.decode_string("ok: 1\nkey: *nope")
        assert(doc == nil and err.op == "serde_yaml.decode_string")
        return err.kind, err.line, err.column, err.reason, tostring(err)
        "#,
    );
    assert_eq!(
        (kind.as_str(), line, column, reason.as_str()),
        ("syntax", 2, 6, "unknown anchor")
    );
    assert_eq!(
        text,
        "serde_yaml.decode_string: syntax: line 2, column 6: unknown anchor"
    );

    let unclosed: (u32, String) = eval(
        r#"local _, err = serde_yaml.decode_string("key: [unclosed"); return err.line, err.reason"#,
    );
    assert_eq!(unclosed.0, 2);
    assert!(
        unclosed.1.contains("did not find expected ',' or ']'"),
        "got: {}",
        unclosed.1
    );
}

#[test]
fn what_plain_data_cannot_hold_is_refused() {
    let kinds: Vec<String> = eval(
        r#"
        local out = {}
        for _, text in { "!Tag x", "a: !Tag {b: 1}", "? [1, 2]\n: v", "a: \255", "a: 1\n---\nb: 2" } do
            local doc, err = serde_yaml.decode_string(text)
            assert(doc == nil and type(err.reason) == "string")
            table.insert(out, err.kind)
        end
        return out
        "#,
    );
    assert_eq!(kinds, ["syntax", "syntax", "syntax", "syntax", "invalid"]);
}

/// serde_yaml stops nesting at its recursion limit; a document nested at exactly the limit that neoc's 127 allows
/// is read, and one past it is refused as `invalid`.
#[test]
fn deeply_nested_yaml_is_an_error_not_a_stack_overflow() {
    let (reason, edge): (String, String) = eval(
        r#"
        local doc, err = serde_yaml.decode_string(("["):rep(100000) .. ("]"):rep(100000))
        assert(doc == nil and err.kind == "syntax")
        local at_limit, limit_err = serde_yaml.decode_string(("["):rep(127) .. ("]"):rep(127))
        assert(at_limit ~= nil and limit_err == nil)
        local past, past_err = serde_yaml.decode_string(("["):rep(128) .. ("]"):rep(128))
        return err.reason, tostring(past == nil and past_err.kind or "read")
        "#,
    );
    assert!(reason.contains("recursion limit"), "got: {reason}");
    assert!(edge == "invalid" || edge == "syntax", "got: {edge}");
}

#[test]
fn encodes_plain_data() {
    let seen: Vec<String> = eval(
        r#"
        return {
            serde_yaml.encode({ name = "bob", age = 25, ratio = 1.5, on = true, tags = { "a", "b" }, server = { host = "localhost" } }),
            serde_yaml.encode(42),
            serde_yaml.encode(true),
            serde_yaml.encode("hello"),
            serde_yaml.encode(nil),
            serde_yaml.encode(serde_yaml.null),
            serde_yaml.encode({ 1, { id = 2 } }),
            serde_yaml.encode({ text = "two\nlines", n = 0 / 0 }),
            serde_yaml.encode({ [1] = "a", [2] = "b", note = "c" }),
            serde_yaml.encode({}),
        }
        "#,
    );
    assert_eq!(
        seen,
        [
            "age: 25\nname: bob\non: true\nratio: 1.5\nserver:\n  host: localhost\ntags:\n- a\n- b\n",
            "42\n",
            "true\n",
            "hello\n",
            "null\n",
            "null\n",
            "- 1\n- id: 2\n",
            "n: null\ntext: |-\n  two\n  lines\n",
            "'1': a\n'2': b\nnote: c\n",
            "{}\n",
        ]
    );
}

#[test]
fn round_trips() {
    let ok: bool = eval(
        r#"
        local original = { user = { name = "carol", active = true, scores = { 1, 2.5 } }, list = { { id = 1 }, { id = 2 } }, none = serde_yaml.null }
        local decoded = assert(serde_yaml.decode_string((assert(serde_yaml.encode(original)))))
        assert(decoded.user.name == "carol" and decoded.user.active == true and decoded.user.scores[2] == 2.5)
        assert(decoded.list[2].id == 2 and decoded.none == serde_yaml.null)
        local first = assert(serde_yaml.decode_string("ports: []\nlabels: {}\n"))
        local empty = assert(serde_yaml.decode_string((assert(serde_yaml.encode(first)))))
        assert(#empty.ports == 0 and next(empty.labels) == nil)
        return serde_yaml.decode_string((serde_yaml.encode(42))) == 42
        "#,
    );
    assert!(ok);
}

/// A buffer is refused, never turned into a sequence of numbers.
#[test]
fn a_buffer_is_refused() {
    let refused: Vec<String> = eval(
        r#"
        local deep = { buffer.create(2) }
        for _ = 2, 100 do
            deep = { inner = deep }
        end
        local out = {}
        for _, value in { buffer.create(2), { list = { 1, buffer.create(2) } }, deep } do
            local result, err = serde_yaml.encode(value)
            assert(result == nil and err.kind == "unsupported")
            table.insert(out, err.reason)
        end
        return out
        "#,
    );
    assert_eq!(refused.len(), 3);
    assert!(
        refused.iter().all(|reason| reason.contains("buffer")),
        "{refused:#?}"
    );
}

#[test]
fn what_is_not_plain_data_is_unsupported() {
    let kinds: Vec<String> = eval(
        r#"
        local cyclic = {}
        cyclic.self = cyclic
        local deep = {}
        for _ = 1, 100000 do deep = { deep } end
        local out = {}
        for _, value in { print, { f = print }, cyclic, deep, { [1] = "a", [3] = "c" }, { [true] = 1 }, "\255", coroutine.create(print), vector.create(1, 2, 3) } do
            local result, err = serde_yaml.encode(value)
            assert(result == nil, tostring(result))
            table.insert(out, err.kind)
        end
        return out
        "#,
    );
    assert_eq!(kinds, vec!["unsupported"; 9]);
}

#[test]
fn a_wrong_argument_raises() {
    for code in [
        "return serde_yaml.decode_string(42)",
        "return serde_yaml.decode_string(nil)",
        "return serde_yaml.decode(42)",
        "return serde_yaml.decode({})",
        "return serde_yaml.decode({ read_all = 1 })",
        "return serde_yaml.decode('a: 1')",
        "return serde_yaml.encode_to({ x = 1 }, 'writer')",
        "return serde_yaml.encode_to({ x = 1 }, { write = true })",
        "return serde_yaml.encode_to(1)",
    ] {
        let message = raised(code);
        assert!(message.contains("argument #"), "{code}: {message}");
    }
    assert!(
        raised("return serde_yaml.decode_string(42)")
            .contains("serde_yaml.decode_string: argument #1 'text'")
    );
    assert!(
        raised("return serde_yaml.decode({})")
            .contains("serde_yaml.decode: argument #1 'reader': expected a Reader")
    );
    assert!(
        raised("return serde_yaml.encode_to(1, 'writer')")
            .contains("serde_yaml.encode_to: argument #2 'writer': expected a Writer")
    );
}

#[test]
fn decode_reads_a_reader_to_its_end() {
    let ok: bool = eval(
        r##"
        local function reader(text)
            local rest = text
            return {
                read_all = function(_self)
                    local all = rest
                    rest = ""
                    return all
                end,
            }
        end
        local source = reader("# kept\nname: alice\ntags: [a, b]\n")
        local doc, err = serde_yaml.decode(source)
        assert(err == nil and source:read_all() == "")
        assert(doc.name == "alice" and doc.tags[2] == "b")
        assert(serde_yaml.decode({ read_all = function() return buffer.fromstring("a: 1") end }).a == 1)
        return serde_yaml.decode(reader("")) == serde_yaml.null
        "##,
    );
    assert!(ok);
}

#[test]
fn what_a_reader_gives_can_fail_three_ways() {
    let seen: Vec<String> = eval(
        r#"
        local function reader(text) return { read_all = function() return text end } end
        local doc, syntax = serde_yaml.decode(reader("key: [unclosed"))
        assert(doc == nil and syntax.kind == "syntax" and syntax.line >= 1)
        local _, invalid = serde_yaml.decode(reader("a: 1\n---\nb: 2\n"))
        assert(invalid.kind == "invalid")
        local _, failed = serde_yaml.decode({ read_all = function() return nil, { message = "the pipe is closed" } end })
        assert(failed.kind == "io" and failed.reason == "the pipe is closed")
        local _, text_error = serde_yaml.decode({ read_all = function() return nil, "no such file" end })
        assert(text_error.reason == "no such file")
        local _, raised = serde_yaml.decode({ read_all = function() error("reader exploded") end })
        assert(raised.kind == "io" and raised.reason:find("reader exploded", 1, true))
        local _, neither = serde_yaml.decode({ read_all = function() return 42 end })
        assert(neither.kind == "io" and neither.reason == "read_all gave neither bytes nor an error")
        return { syntax.op, invalid.op, tostring(failed) }
        "#,
    );
    assert_eq!(
        seen,
        [
            "serde_yaml.decode",
            "serde_yaml.decode",
            "serde_yaml.decode: io: the pipe is closed"
        ]
    );
}

#[test]
fn encode_to_writes_what_encode_gives_and_needs_true() {
    let (ok, written): (bool, String) = eval(
        r#"
        local written = {}
        local writer = { write = function(_self, data) table.insert(written, data) return true end }
        local ok, err = serde_yaml.encode_to({ name = "bob", tags = { "a", "b" } }, writer)
        assert(ok == true and err == nil)
        -- a writer that does not say it succeeded has not
        local _, silent = serde_yaml.encode_to({ a = 1 }, { write = function() end })
        assert(silent.kind == "io" and silent.reason == "write gave neither true nor an error")
        local _, falsy = serde_yaml.encode_to({ a = 1 }, { write = function() return false end })
        assert(falsy.kind == "io")
        return serde_yaml.encode_to(serde_yaml.null, writer), table.concat(written)
        "#,
    );
    assert!(ok);
    assert_eq!(written, "name: bob\ntags:\n- a\n- b\nnull\n");
}

#[test]
fn encode_to_fails_typed_and_writes_nothing_it_cannot_encode() {
    let (seen, writes): (Vec<String>, u32) = eval(
        r#"
        local writes = 0
        local writer = { write = function() writes += 1 return true end }
        local _, unsupported = serde_yaml.encode_to({ data = buffer.create(2) }, writer)
        assert(unsupported.kind == "unsupported")
        local _, f = serde_yaml.encode_to({ f = print }, writer)
        assert(f.kind == "unsupported")
        local ok, failed = serde_yaml.encode_to({ a = 1 }, { write = function() return nil, { message = "read-only" } end })
        assert(ok == nil and failed.kind == "io" and failed.reason == "read-only")
        local _, raised = serde_yaml.encode_to({ a = 1 }, { write = function() error("disk full") end })
        assert(raised.kind == "io" and raised.reason:find("disk full", 1, true))
        return { unsupported.op, tostring(failed) }, writes
        "#,
    );
    assert_eq!(writes, 0, "nothing reaches the writer");
    assert_eq!(
        seen,
        [
            "serde_yaml.encode_to",
            "serde_yaml.encode_to: io: read-only"
        ]
    );
}

/// A userdata with the methods stands in for a `std:io` `Reader` and `Writer` as neoc hands them to a script.
#[test]
fn a_userdata_with_the_methods_is_a_reader_and_a_writer() {
    struct Source(&'static str);
    impl LuaUserData for Source {
        fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
            methods.add_method("read_all", |_, this, ()| Ok(this.0));
        }
    }
    struct Sink;
    impl LuaUserData for Sink {
        fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
            methods.add_method("write", |lua, _, data: String| {
                lua.globals().set("written", data)?;
                Ok(true)
            });
        }
    }
    let lua = engine();
    lua.globals()
        .set("source", lua.create_userdata(Source("x: [1]\n")).unwrap())
        .unwrap();
    lua.globals()
        .set("sink", lua.create_userdata(Sink).unwrap())
        .unwrap();
    let (read, written): (bool, String) = lua
        .load(
            r#"
            local doc = assert(serde_yaml.decode(source))
            assert(serde_yaml.encode_to({ y = true }, sink))
            return doc.x[1] == 1, written
            "#,
        )
        .eval()
        .unwrap();
    assert!(read);
    assert_eq!(written, "y: true\n");
    let message = lua
        .load("return serde_yaml.decode(sink)")
        .eval::<LuaValue>()
        .unwrap_err()
        .to_string();
    assert!(message.contains("expected a Reader"), "{message}");
}
