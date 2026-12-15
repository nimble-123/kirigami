CLASS zcl_params DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS a
      IMPORTING
        iv_a TYPE i iv_b TYPE i.
    METHODS b
      IMPORTING iv_a TYPE i EXPORTING ev_b TYPE i.
    METHODS c
      IMPORTING
        iv_a TYPE i
        iv_b TYPE i.
    METHODS on_event FOR EVENT changed OF zcl_params IMPORTING sender name.
    EVENTS changed EXPORTING VALUE(name) TYPE string.
ENDCLASS.

CLASS zcl_params IMPLEMENTATION.
  METHOD a.
  ENDMETHOD.
  METHOD b.
  ENDMETHOD.
  METHOD c.
  ENDMETHOD.
  METHOD on_event.
  ENDMETHOD.
ENDCLASS.
