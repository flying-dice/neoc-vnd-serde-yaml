-- serde_yaml's operations for the kit's bench: this module under neoc, the pure-Lua lua-tinyyaml (pinned in kit.toml)
-- under LuaJIT, over the documents in workloads.lua. tinyyaml only reads YAML, so decoding is the one operation
-- benched: nothing here stands in for an encoder, and the encode and reader and writer calls are not benched.
-- The two sides represent a document differently (tinyyaml's null is a table of its own, its empty sequence and
-- empty mapping are the same table, a number may be a float where the other has an integer), so `check` reduces each
-- side's result to one canonical text before the kit compares them.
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
    table.insert(operations, { name = "decode_" .. size, fn = decode, input = text, check = canonical })
end
harness.run(operations)
