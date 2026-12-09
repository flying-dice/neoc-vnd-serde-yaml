Feature: Know why something cannot be converted
  As a module developer
  I want to be told why text or data cannot be converted, without my script crashing,
  and a mistake in how I call the library to fail loudly
  So that I can handle bad input and fix bad code

  Scenario: Text that breaks YAML's grammar is reported where it stopped
    When I ask what went wrong decoding a document that breaks on its second line
    Then I get the value "syntax at line 3, column 1: did not find expected ',' or ']' at line 3 column 1, while parsing a flow sequence at line 2 column 6"

  Scenario: An alias with no anchor is reported where it is
    When I ask what went wrong decoding a document with an unknown alias
    Then I get the value "syntax at line 2, column 6: unknown anchor"

  Scenario: A tagged value is refused
    When I decode a tagged value
    Then I get nil and a message

  Scenario: A key that is a sequence is refused
    When I decode a key that is a sequence
    Then I get nil and a message

  Scenario: Text that is not UTF-8 is reported
    When I decode text that is not UTF-8
    Then I get nil and a message

  Scenario: A text with several documents is refused as a whole
    When I ask what went wrong decoding a text with two documents
    Then I get the value "invalid: deserializing from YAML containing more than one document is not supported"

  Scenario Outline: Data YAML cannot hold is reported
    When I ask what went wrong encoding <value>
    Then I get the value "unsupported"

    Examples:
      | value                            |
      | { f = function() end }           |
      | { [1] = "a", [3] = "c" }         |
      | { [true] = "yes" }               |
      | coroutine.create(function() end) |
      | a string that is not UTF-8       |
      | buffer.create(2)                 |
      | vector.create(1, 2, 3)           |

  Scenario: Passing something other than text to decode_string is a programming error
    When I pass the number 42 to decode
    Then the call raises "expected a string"
