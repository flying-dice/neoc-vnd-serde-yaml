Feature: Edit a YAML document without corrupting it
  As a module developer
  I want a document I decode and encode again to come back the same
  So that I can read a file, change it, and write it back

  Scenario: A document survives decoding and encoding
    When the YAML name: ada\ntags: [a, b]\nport: null\nratio: 0.5\n is decoded and encoded again
    Then I get YAML equivalent to name: ada\ntags: [a, b]\nport: null\nratio: 0.5\n

  Scenario: An empty sequence stays a sequence, and an empty mapping a mapping
    When the YAML ports: []\nlabels: {}\n is decoded and encoded again
    Then I get the YAML text labels: {}\nports: []\n

  Scenario: Data survives encoding and decoding
    When the value { name = "ada", tags = { "a", "b" }, nested = { depth = 2 }, none = serde_yaml.null } is encoded and decoded again
    Then I get the value { name = "ada", tags = { "a", "b" }, nested = { depth = 2 }, none = serde_yaml.null }
