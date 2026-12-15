CLASS zcl_foobar16 DEFINITION PUBLIC.
  PUBLIC SECTION.
    METHODS foo.
ENDCLASS.
CLASS zcl_foobar16 IMPLEMENTATION.
  METHOD foo.
    "! not really abapdoc
    WRITE: / 'hello'.
  ENDMETHOD.
ENDCLASS.
