Feature: Read and write YAML through a reader and a writer
  As a module developer
  I want to read a document from a std:io Reader and write one to a std:io Writer
  So that I can read a file or a socket, or write to one, without building the text myself

  Scenario: A document is read from a std:io Reader to its end
    When I read name: ada\ntags: [a, b]\nport: null\n from a std:io reader
    Then the result is { name = "ada", port = serde_yaml.null, tags = { "a", "b" } }

  Scenario: Only what is left of a std:io Reader is read
    When I read the rest of a std:io reader that held a line, then rest: true\n
    Then the result is { rest = true }

  Scenario: Text that is not YAML in a std:io Reader is reported where it stopped
    When I ask what went wrong reading a document that breaks on its second line from a std:io reader
    Then the result is "syntax at line 3, column 1: did not find expected ',' or ']' at line 3 column 1, while parsing a flow sequence at line 2 column 6"

  Scenario: A text with several documents in a std:io Reader is refused
    When I ask what went wrong reading a text with two documents from a std:io reader
    Then the result is "invalid: deserializing from YAML containing more than one document is not supported"

  Scenario: A std:io Writer is not a Reader
    When I read from a std:io writer
    Then the call raises, saying "argument #1 'reader': expected a Reader"

  Scenario: A document is written to a std:io Writer
    When I write { result = "ok", list = { 1, 2 } } to a std:io writer
    Then the result is "list:\n- 1\n- 2\nresult: ok\n"

  Scenario: Nothing is written to a std:io Writer when the value cannot be encoded
    When I write data nested 200 levels deep to a std:io writer, and ask what it kept
    Then the result is "unsupported, nothing written"

  Scenario: A std:io Reader is not a Writer
    When I write { a = 1 } to a std:io reader
    Then the call raises, saying "argument #2 'writer': expected a Writer"

  Scenario: A table of functions stands in for a Reader
    When I call serde_yaml.decode({ read_all = function() return "x: [1, 2]\n" end })
    Then I get the value { x = { 1, 2 } }

  Scenario: A table of functions stands in for a Writer
    When I call (function() local out = {} serde_yaml.encode_to({ ok = true }, { write = function(_, data) table.insert(out, data) return true end }) return table.concat(out) end)()
    Then I get the value "ok: true\n"

  Scenario: A reader that reports an error is an io error
    When I ask what went wrong reading from a table whose read_all returns nil and "disk gone"
    Then I get the value "io: disk gone"

  Scenario: A writer that reports an error is an io error
    When I ask what went wrong writing to a table whose write returns nil and "read-only"
    Then I get the value "io: read-only"

  Scenario: A writer that does not report success has not succeeded
    When I ask what went wrong writing to a table whose write returns nothing
    Then I get the value "io: write gave neither true nor an error"
