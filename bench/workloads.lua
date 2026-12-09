-- The documents serde_yaml is measured and specified with, defined once. Plain Lua that runs unchanged under neoc
-- (Luau) and OpenResty's LuaJIT: bench.lua times decoding them, benches/units.rs counts the instructions of the same
-- calls, and sizes.feature round-trips documents from 4 KB to 5 MB.
local workloads = {}

-- One record holding every kind of YAML value this module reads as plain data: a mapping, nesting, a flow sequence of
-- mixed values, an empty sequence and an empty mapping, double-quoted text with escapes and non-ASCII, a negative
-- number, a fraction, an exponent, true, false and null.
local record = [[
- id: %d
  name: item-%d
  text: "Zoë \"quoted\" \\ ✓\nline two"
  negative: -%d
  fraction: %d.25
  exponent: 1.5e3
  yes: true
  'no': false
  none: null
  list: [1, two, 3.5, false, null]
  empty_list: []
  empty_map: {}
  nested:
    deep:
      deeper:
        - key: value
]]

-- A YAML document of at least `bytes` bytes: `records:` holding a block sequence of the record.
function workloads.document(bytes)
    local records, size = {}, 0
    while size < bytes do
        local i = #records + 1
        local text = string.format(record, i, i, i, i)
        -- the sequence sits under `records:`, indented by two spaces
        records[i] = "  " .. (string.gsub(string.sub(text, 1, -2), "\n", "\n  ")) .. "\n"
        size = size + #records[i]
    end
    return "records:\n" .. table.concat(records)
end

-- The documents the benches time: small enough that the cost of a call shows, large enough that the cost per value
-- does.
workloads.sizes = { small = 4 * 1024, large = 512 * 1024 }

return workloads
