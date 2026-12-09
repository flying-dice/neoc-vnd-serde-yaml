Feature: Documents of every size
  As a module developer
  I want documents from a few kilobytes to several megabytes, holding every kind of value, to decode and
  encode back the same
  So that I can trust it with small config files and large exports alike

  Scenario Outline: A <size> document with every kind of value survives decoding and encoding
    When a document of at least <size> holding every kind of YAML value is decoded and encoded again
    Then the YAML is equivalent to the original

    Examples:
      | size   |
      | 4 KB   |
      | 8 KB   |
      | 16 KB  |
      | 32 KB  |
      | 64 KB  |
      | 128 KB |
      | 256 KB |
      | 512 KB |
      | 1 MB   |
      | 2 MB   |
      | 4 MB   |
      | 5 MB   |
