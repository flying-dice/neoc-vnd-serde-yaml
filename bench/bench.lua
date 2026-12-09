-- serde_yaml's operations for the kit's bench: this module under neoc, the pure-Lua lua-tinyyaml (pinned in kit.toml)
-- under LuaJIT, over the documents in workloads.lua. tinyyaml only reads YAML, so decoding is the one operation
-- benched: nothing here stands in for an encoder, and the encode and reader and writer calls are not benched.
--
-- Two differences between the sides, handled differently:
--  * Representation (equivalent values): tinyyaml's null is a table of its own, its empty sequence and empty mapping
--    are the same table, a number may be a float where the other has an integer. `check` reduces each side's result
--    to one canonical text before the kit compares them; nothing else is normalised.
--  * Meaning (a construct the two parse differently): inside a flow sequence tinyyaml reads the plain scalars `false`
--    and `null` as the strings "false" and "null" (its parseflowstyle takes them as raw text; only block scalars
--    are resolved), where this module, as YAML 1.2 says, reads a boolean and a null. These are not equal values, so
--    they are not normalised. The timed tape is the common subset: the same record with those two flow items
--    quoted, which both sides read as the same strings. Booleans and null in block position (`yes`, `no`, `none`)
--    stay in the tape and compare equal. The full dataset in workloads.lua, flow `false` and `null` included, is
--    what the Gherkin features and the unit benches run, so native coverage is untouched; the timed comparison
--    with tinyyaml only speaks for the common subset.
local harness = require("harness")
local workloads = require("workloads")

local decode
if jit then
    local tinyyaml = require("tinyyaml")
    local options = { timestamps = false }
    decode = function(text)
        return tinyyaml.parse(text, options)
    end
else
    decode = require("serde_yaml").decode_string
end

-- A document as one text: tables by their sorted keys, null as "null", an empty table as "[]", numbers by value.
local function canonical(value)
    local kind = type(value)
    if kind == "table" and getmetatable(value) ~= nil and tostring(value) == "yaml.null" then
        return "null"
    elseif kind == "userdata" or kind == "nil" then
        return "null"
    elseif kind == "number" then
        return string.format("%.14g", value)
    elseif kind == "string" then
        return string.format("%q", value)
    elseif kind ~= "table" then
        return tostring(value)
    end
    local parts, keys = {}, {}
    for key in pairs(value) do
        keys[#keys + 1] = key
    end
    if #keys == 0 then
        return "[]"
    end
    table.sort(keys, function(a, b)
        return tostring(a) < tostring(b)
    end)
    for _, key in ipairs(keys) do
        parts[#parts + 1] = tostring(key) .. "=" .. canonical(value[key])
    end
    return "{" .. table.concat(parts, ",") .. "}"
end

local operations = {}
for _, size in ipairs({ "small", "large" }) do
    local text = workloads.document(workloads.sizes[size])
    -- the common-subset tape: quote the two flow-sequence scalars tinyyaml reads as text (see the header)
    local count
    text, count = string.gsub(text, "list: %[1, two, 3%.5, false, null%]", 'list: [1, two, 3.5, "false", "null"]')
    assert(count > 0, "workloads.lua's flow sequence changed: update the common-subset tape")
    table.insert(operations, { name = "decode_" .. size, fn = decode, input = text, check = canonical })
end
harness.run(operations)
