//! The executable spec: the Gherkin features in `features/`, plus the standard ones neoc-module-spec ships (require,
//! types, performance), run against the built module as a black box by the neoc module kit (`neoc-kit spec`).
//!
//! YAML is compared here by reading it with the `serde_yaml` crate, independently of the module; Luau values are
//! compared in Luau.

use std::process::Command;

use cucumber::{then, when};
use neoc_module_spec::{HELPERS, Spec, luau_text, run_script};

/// Named inputs a table cell cannot spell, beyond the ones every module has (`neoc_module_spec::fixture`).
fn fixture(name: &str) -> Option<String> {
    match name {
        "a document nested 200 levels deep" => {
            Some(r#"string.rep("[", 200) .. string.rep("]", 200)"#.into())
        }
        "a document nested 100000 levels deep" => {
            Some(r#"string.rep("[", 100000) .. string.rep("]", 100000)"#.into())
        }
        "text that is not UTF-8" => Some(r#""a: \255""#.into()),
        "a document that breaks on its second line" => Some(r#""ok: 1\nkey: [unclosed""#.into()),
        "a text with two documents" => Some(r#""a: 1\n---\nb: 2\n""#.into()),
        "a tagged value" => Some(r#""!Tag x""#.into()),
        "a key that is a sequence" => Some(r#""? [1, 2]\n: v""#.into()),
        "a document with an unknown alias" => Some(r#""ok: 1\nkey: *nope""#.into()),
        _ => neoc_module_spec::fixture(name),
    }
}

/// Luau for a step's YAML text: the fixture it names, or the text itself (`\n` in it is a line break).
fn text(yaml: &str) -> String {
    fixture(yaml).unwrap_or_else(|| luau_text(&yaml.replace("\\n", "\n")))
}

/// A function of a script that says what went wrong in a decoding error: `<kind> at line L, column C: <reason>`, or
/// `<kind>: <reason>` for an error with no place.
const SAID: &str = r#"function(_, e) if e.line then return e.kind .. " at line " .. e.line .. ", column " .. e.column .. ": " .. e.reason end return e.kind .. ": " .. e.reason end"#;

/// The call with a text result on one line, as the result protocol needs: a line break in it is `\1`, which
/// `lines_of` turns back. An error is returned as it is.
fn one_line(call: &str) -> String {
    format!(
        "(function() local text, err = {call} if text == nil then return nil, err end \
         return (string.gsub(text, \"\\n\", \"\\1\")) end)()"
    )
}

/// A one-line result with its line breaks back.
fn lines_of(text: String) -> String {
    text.replace('\u{1}', "\n")
}

// ---------------------------------------------------------------- encode and decode

#[when(regex = r"^I encode (.+)$")]
fn encode(world: &mut Spec, value: String) {
    world.call = Some(one_line(&format!(
        "serde_yaml.encode({})",
        fixture(&value).unwrap_or(value)
    )));
}

#[when(regex = r"^I decode (.+)$")]
fn decode(world: &mut Spec, yaml: String) {
    world.call = Some(format!("serde_yaml.decode_string({})", text(&yaml)));
}

#[when(regex = r"^the YAML (.+) is decoded and encoded again$")]
fn decode_encode(world: &mut Spec, yaml: String) {
    world.call = Some(one_line(&format!(
        "serde_yaml.encode((serde_yaml.decode_string({})))",
        text(&yaml)
    )));
}

#[when(regex = r"^the value (.+) is encoded and decoded again$")]
fn encode_decode(world: &mut Spec, value: String) {
    world.call = Some(format!(
        "serde_yaml.decode_string((serde_yaml.encode({value})))"
    ));
}

#[when(regex = r"^I ask what went wrong decoding (.+)$")]
fn decode_said(world: &mut Spec, yaml: String) {
    world.call = Some(format!(
        "(function() return ({SAID})(serde_yaml.decode_string({})) end)()",
        text(&yaml)
    ));
}

#[when(regex = r"^I ask what went wrong encoding (.+)$")]
fn encode_said(world: &mut Spec, value: String) {
    world.call = Some(format!(
        "(function() local _, e = serde_yaml.encode({}) return e.kind end)()",
        fixture(&value).unwrap_or(value)
    ));
}

#[when(regex = r"^I pass the number (\d+) to decode$")]
fn decode_number(world: &mut Spec, number: String) {
    world.call = Some(format!("serde_yaml.decode_string({number})"));
}

#[when(regex = r"^I ask what went wrong reading from a table whose read_all returns nil and (.+)$")]
fn reader_fails(world: &mut Spec, error: String) {
    world.call = Some(format!(
        "(function() local _, e = serde_yaml.decode({{ read_all = function() return nil, {error} end }}) \
         return e.kind .. \": \" .. e.reason end)()"
    ));
}

#[when(regex = r"^I ask what went wrong writing to a table whose write returns nil and (.+)$")]
fn writer_fails(world: &mut Spec, error: String) {
    world.call = Some(format!(
        "(function() local _, e = serde_yaml.encode_to({{ a = 1 }}, {{ write = function() return nil, {error} end }}) \
         return e.kind .. \": \" .. e.reason end)()"
    ));
}

#[when(regex = r"^I ask what went wrong writing to a table whose write returns nothing$")]
fn writer_silent(world: &mut Spec) {
    world.call = Some(
        "(function() local _, e = serde_yaml.encode_to({ a = 1 }, { write = function() end }) \
         return e.kind .. \": \" .. e.reason end)()"
            .into(),
    );
}

/// What the module's YAML text says, read by the `serde_yaml` crate.
fn yaml_of(text: &str) -> yaml::Value {
    yaml::from_str(text).unwrap_or_else(|e| panic!("{text:?} is not YAML: {e}"))
}

#[then(regex = r"^I get the YAML text (.+)$")]
fn exact_yaml(world: &mut Spec, expected: String) {
    assert_eq!(lines_of(world.value_text()), expected.replace("\\n", "\n"));
}

#[then(regex = r"^I get YAML equivalent to (.+)$")]
fn equivalent_yaml(world: &mut Spec, expected: String) {
    let got = lines_of(world.value_text());
    assert_eq!(
        yaml_of(&got),
        yaml_of(&expected.replace("\\n", "\n")),
        "got {got:?}"
    );
}

// ---------------------------------------------------------------- std:io readers and writers

/// What an io scenario does, as the Luau of a function that returns its result: `@neoc/io` is a module a script has to
/// be granted, which the generic steps' runner does not do, so these scenarios run their own.
#[derive(Default)]
struct Stream(String);

/// Runs the scenario's call in neoc, with the module and `@neoc/io` granted, and returns its one result line: `raised`
/// and the error, or `value` and what `check` (Luau that sees the result as `value`) printed.
fn run_stream(world: &mut Spec, check: &str) -> (String, String) {
    let call = world.state::<Stream>().0.clone();
    let script = format!(
        "local serde_yaml = require(\"serde_yaml\")\nlocal io = require(\"@neoc/io\")\n{HELPERS}\n\
         local ok, value = pcall({call})\n\
         if not ok then print(\"raised\\t\" .. (string.gsub(tostring(value), \"%s+\", \" \"))) return end\n\
         {check}\n"
    );
    let output = Command::new(neoc_module_spec::neoc())
        .args(["run", "--no-prompt", "--allow", "serde_yaml,@neoc/io"])
        .arg(script_file(&script))
        .env("LUA_CPATH", cpath())
        .output()
        .unwrap_or_else(|e| panic!("cannot run neoc: {e}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "neoc failed: {}\n{stdout}",
        String::from_utf8_lossy(&output.stderr)
    );
    let line = stdout.lines().last().unwrap_or_default();
    let (kind, detail) = line.split_once('\t').unwrap_or((line, ""));
    (kind.to_owned(), detail.to_owned())
}

/// A file of its own in the scratch folder for a script.
fn script_file(script: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let file = neoc_module_spec::scratch("stream-scripts").join(format!(
        "scenario{}.luau",
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&file, script).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    file
}

/// The `LUA_CPATH` that finds the library under test.
fn cpath() -> String {
    let library = neoc_module_spec::library();
    let ext = library.extension().unwrap_or_default().to_string_lossy();
    format!("{}/neoc-?.{ext}", library.parent().unwrap().display())
}

#[when(regex = r"^I read (.+) from a std:io reader$")]
fn read_reader(world: &mut Spec, yaml: String) {
    world.state::<Stream>().0 = format!(
        "function() return serde_yaml.decode(io.from_string({})) end",
        text(&yaml)
    );
}

#[when(regex = r"^I read the rest of a std:io reader that held a line, then (.+)$")]
fn read_rest(world: &mut Spec, yaml: String) {
    world.state::<Stream>().0 = format!(
        "function() local reader = io.from_string(\"# skipped\\n\" .. {}) reader:read_line() \
         return serde_yaml.decode(reader) end",
        text(&yaml)
    );
}

#[when(regex = r"^I ask what went wrong reading (.+) from a std:io reader$")]
fn read_reader_said(world: &mut Spec, yaml: String) {
    world.state::<Stream>().0 = format!(
        "function() return ({SAID})(serde_yaml.decode(io.from_string({}))) end",
        text(&yaml)
    );
}

#[when(regex = r"^I read from a std:io writer$")]
fn read_from_writer(world: &mut Spec) {
    world.state::<Stream>().0 = "function() return serde_yaml.decode(io.buffer()) end".into();
}

#[when(regex = r"^I write (.+) to a std:io writer$")]
fn write_writer(world: &mut Spec, value: String) {
    world.state::<Stream>().0 = format!(
        "function() local sink = io.buffer() assert(serde_yaml.encode_to({}, sink)) return sink:contents() end",
        fixture(&value).unwrap_or(value)
    );
}

#[when(regex = r"^I write (.+) to a std:io writer, and ask what it kept$")]
fn write_writer_said(world: &mut Spec, value: String) {
    world.state::<Stream>().0 = format!(
        "function() local sink = io.buffer() local _, e = serde_yaml.encode_to({}, sink) \
         return e.kind .. \", \" .. (if sink:contents() == \"\" then \"nothing written\" else \"something written\") end",
        fixture(&value).unwrap_or(value)
    );
}

#[when(regex = r"^I write (.+) to a std:io reader$")]
fn write_to_reader(world: &mut Spec, value: String) {
    world.state::<Stream>().0 = format!(
        "function() return serde_yaml.encode_to({}, io.from_string(\"\")) end",
        fixture(&value).unwrap_or(value)
    );
}

#[then(regex = r"^the result is (.+)$")]
fn stream_result(world: &mut Spec, expected: String) {
    let (kind, detail) = run_stream(
        world,
        &format!("print(equal(value, {expected}) and \"equal\" or \"differs\\t\" .. show(value))"),
    );
    assert_eq!(kind, "equal", "{detail}");
}

#[then(regex = r#"^the call raises, saying "(.+)"$"#)]
fn stream_raises(world: &mut Spec, said: String) {
    let (kind, detail) = run_stream(world, r#"print("value\t" .. show(value))"#);
    assert_eq!(kind, "raised", "{detail}");
    assert!(detail.contains(&said), "{detail} does not say {said}");
}

// ---------------------------------------------------------------- documents of every size

/// A sized document: the bytes asked for, the text, and the text after decoding and encoding it again.
#[derive(Default)]
struct Sized(usize, String, String);

/// bench/workloads.lua: the documents the benches time, built here at any size.
const WORKLOADS: &str = include_str!("../bench/workloads.lua");

#[when(
    regex = r"^a document of at least (\d+) (KB|MB) holding every kind of YAML value is decoded and encoded again$"
)]
fn sized_document(world: &mut Spec, amount: usize, unit: String) {
    let bytes = amount * if unit == "MB" { 1 << 20 } else { 1 << 10 };
    let script = format!(
        "local workloads = (function()\n{WORKLOADS}\nend)()\n\
         local serde_yaml = require(\"serde_yaml\")\n\
         local document = workloads.document({bytes})\n\
         local value, decode_err = serde_yaml.decode_string(document)\n\
         assert(value ~= nil, decode_err and decode_err.message)\n\
         local again, encode_err = serde_yaml.encode(value)\n\
         assert(again ~= nil, encode_err and encode_err.message)\n\
         print(\"original\\t\" .. (string.gsub(document, \"\\n\", \"\\1\")))\n\
         print(\"encoded\\t\" .. (string.gsub(again, \"\\n\", \"\\1\")))\n"
    );
    let output = run_script(&script);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 output");
    let line = |prefix: &str| {
        stdout
            .lines()
            .find_map(|l| l.strip_prefix(prefix))
            .unwrap_or_else(|| panic!("no {prefix} line"))
            .replace('\u{1}', "\n")
    };
    *world.state() = Sized(bytes, line("original\t"), line("encoded\t"));
}

/// YAML equality with numbers compared by value: 1.5e3 written back as 1500 is the same number.
fn same(a: &yaml::Value, b: &yaml::Value) -> bool {
    use yaml::Value::{Mapping, Number, Sequence};
    match (a, b) {
        (Number(x), Number(y)) => x.as_f64() == y.as_f64(),
        (Sequence(x), Sequence(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y))
        }
        (Mapping(x), Mapping(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[then(regex = r"^the YAML is equivalent to the original$")]
fn equivalent_to_original(world: &mut Spec) {
    let Sized(bytes, original, encoded) = world.state::<Sized>();
    assert!(
        original.len() >= *bytes,
        "the document is {} bytes, under {bytes}",
        original.len()
    );
    let (original, encoded) = (yaml_of(original), yaml_of(encoded));
    assert!(
        same(&original, &encoded),
        "the document changed on its way through decode and encode"
    );
}

fn main() {
    neoc_module_spec::run(env!("CARGO_MANIFEST_DIR"));
}
