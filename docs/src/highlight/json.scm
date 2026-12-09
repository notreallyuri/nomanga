(comment) @comment

(string) @string

(pair
  key: (_) @variable)

(escape_sequence) @escape

(number) @number

[
  (null)
  (true)
  (false)
] @constant

[
  ":"
  ","
] @punctuation.delimiter

[
  "{"
  "}"
  "["
  "]"
] @punctuation.bracket
