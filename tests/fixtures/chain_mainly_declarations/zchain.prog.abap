REPORT zchain.
DATA: a TYPE i,
      b TYPE i.
CLEAR: a, b.
  CALL METHOD: bar, baz.
CALL METHOD:
  foo,
  "comment
  qux.
WRITE: / a, b.
PERFORM: one, two.
