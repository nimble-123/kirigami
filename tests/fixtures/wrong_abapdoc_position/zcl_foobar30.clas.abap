CLASS zcl_foobar30 DEFINITION PUBLIC.
  PUBLIC SECTION.
    METHODS foo.
ENDCLASS.
CLASS zcl_foobar30 IMPLEMENTATION.
  METHOD foo.
    "! not really abapdoc

    WRITE: / 'hello'.
  ENDMETHOD.
ENDCLASS.
