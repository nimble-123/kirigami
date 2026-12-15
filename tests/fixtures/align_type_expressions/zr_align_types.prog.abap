REPORT zr_align_types.

TYPES: BEGIN OF ty_bad,
         bar TYPE i,
         foobar TYPE i,
         len(10) TYPE c,
         implicit,
         BEGIN OF nested,
           a TYPE i,
           bb   TYPE i,
         END OF nested,
       END OF ty_bad.

TYPES: BEGIN OF ty_good,
         bar    TYPE i,
         foobar TYPE i,
       END OF ty_good.

TYPES: BEGIN OF ty_include,
         bar TYPE i,
         foobar TYPE i.
         INCLUDE TYPE ty_good.
TYPES: END OF ty_include.

TYPES: BEGIN OF ty_same_row, a TYPE i, bb TYPE i, END OF ty_same_row.

INTERFACE lif.
  METHODS bar
    IMPORTING
      foo TYPE i
      !foobar TYPE i
      VALUE(x)    TYPE i
    RETURNING
      VALUE(result) TYPE i.
  EVENTS changed
    EXPORTING
      VALUE(a) TYPE i
      VALUE(abc) TYPE i.
ENDINTERFACE.
