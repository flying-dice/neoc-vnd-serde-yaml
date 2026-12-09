Feature: Read YAML text into my data
  As a module developer
  I want to pass YAML text to serde_yaml and get plain Luau values back
  So that I can use a config file or a manifest straight away

  Scenario: A mapping becomes a table keyed by name
    When I decode name: ada\nage: 36\n
    Then I get the value { name = "ada", age = 36 }

  Scenario: A sequence becomes a table of its items
    When I decode - build\n- release\n
    Then I get the value { "build", "release" }

  Scenario: Flow and block collections nest
    When I decode jobs:\n  - id: 1\n    tags: [a, b]\n  - {id: 2, tags: []}\n
    Then I get the value { jobs = { { id = 1, tags = { "a", "b" } }, { id = 2, tags = {} } } }

  Scenario: A null member is still there, as serde_yaml.null
    When I decode port: null\nhost: ~\n
    Then I get the value { port = serde_yaml.null, host = serde_yaml.null }

  Scenario Outline: A document can be a single plain value
    When I decode <yaml>
    Then I get the value <value>

    Examples:
      | yaml  | value           |
      | true  | true            |
      | false | false           |
      | ada   | "ada"           |
      | 36    | 36              |
      | null  | serde_yaml.null |
      | ~     | serde_yaml.null |

  Scenario: An empty text is a null document
    When I decode empty text
    Then I get the value serde_yaml.null

  Scenario Outline: Numbers come back as Luau numbers
    When I decode <yaml>
    Then I get the value <value>

    Examples:
      | yaml   | value |
      | 36     | 36    |
      | -7     | -7    |
      | 2.5    | 2.5   |
      | 1e3    | 1000  |
      | 0x10   | 16    |

  Scenario: A whole number past 2^53 comes back as the nearest Luau number
    When I decode 9007199254740993
    Then I get the value 9007199254740992

  Scenario: Not a number, and infinity, are null
    When I decode a: .nan\nb: .inf\n
    Then I get the value { a = serde_yaml.null, b = serde_yaml.null }

  Scenario: A number or boolean key is its text
    When I decode 1: one\ntrue: yes\n
    Then I get the value { ["1"] = "one", ["true"] = "yes" }

  Scenario: A timestamp is its text
    When I decode at: 2001-12-14t21:59:43.10-05:00\n
    Then I get the value { at = "2001-12-14t21:59:43.10-05:00" }

  Scenario: An alias is a copy of what its anchor holds
    When I decode base: &x [1]\ncopy: *x\n
    Then I get the value { base = { 1 }, copy = { 1 } }

  Scenario: A block scalar keeps its lines
    When I decode text: |\n  two\n  lines\n
    Then I get the value { text = "two\nlines\n" }

  Scenario: Comments are ignored
    When I decode # a comment\nname: ada # another\n
    Then I get the value { name = "ada" }

  Scenario: Text can be passed as a buffer
    When I call serde_yaml.decode_string(buffer.fromstring("a: 1"))
    Then I get the value { a = 1 }
