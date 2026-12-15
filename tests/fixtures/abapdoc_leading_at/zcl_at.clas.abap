CLASS zcl_at DEFINITION PUBLIC.
  PUBLIC SECTION.
    "! the first of
    "! @UI.presentationVariant sortOrder
    "! @parameter iv_a | A
    "! @RAISING cx_a | B
    "!   @exception x | C
    "! mail@example.com
    METHODS run IMPORTING iv_a TYPE i RAISING cx_a.
ENDCLASS.

CLASS zcl_at IMPLEMENTATION.
  METHOD run.
  ENDMETHOD.
ENDCLASS.
