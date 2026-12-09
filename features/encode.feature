Feature: Write my data as YAML
  As a module developer
  I want to pass my Luau data to serde_yaml and get YAML back
  So that I can write a config file or a manifest

  Scenario: A table with names becomes a mapping, its keys sorted
    When I encode { name = "ada", admin = true, age = 36 }
    Then I get the YAML text admin: true\nage: 36\nname: ada\n

  Scenario: A table with keys 1 to n becomes a sequence
    When I encode { "build", "release", 3 }
    Then I get the YAML text - build\n- release\n- 3\n

  Scenario: Nested data keeps its shape
    When I encode { user = { login = "ada", tags = { "a", "b" } } }
    Then I get the YAML text user:\n  login: ada\n  tags:\n  - a\n  - b\n

  Scenario: An empty table is an empty mapping
    When I encode {}
    Then I get the YAML text {}\n

  Scenario: Number keys in a mapping are written as text
    When I encode { [1] = "a", [2] = "b", note = "c" }
    Then I get YAML equivalent to '1': a\n'2': b\nnote: c\n

  Scenario: nil and serde_yaml.null are both null
    When I encode { port = serde_yaml.null }
    Then I get the YAML text port: null\n

  Scenario Outline: Plain values are written as YAML values
    When I encode <value>
    Then I get the YAML text <yaml>

    Examples:
      | value | yaml    |
      | nil   | null\\n |
      | 42    | 42\\n   |
      | -7    | -7\\n   |
      | 3.0   | 3\\n    |
      | 1.5   | 1.5\\n  |
      | true  | true\\n |
      | "ada" | ada\\n  |

  Scenario: A number that is not finite is written null
    When I encode { n = 0 / 0, m = math.huge }
    Then I get the YAML text m: null\nn: null\n

  Scenario: Text with line breaks is a block scalar
    When I encode { text = "two\nlines" }
    Then I get the YAML text text: |-\n  two\n  lines\n

  Scenario: Text that would read as another type is quoted
    When I encode { a = "true", b = "42", c = "null" }
    Then I get the YAML text a: 'true'\nb: '42'\nc: 'null'\n
