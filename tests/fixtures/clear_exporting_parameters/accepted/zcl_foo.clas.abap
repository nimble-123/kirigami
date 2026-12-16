CLASS zcl_foo DEFINITION PUBLIC.
  PUBLIC SECTION.
    METHODS foo EXPORTING ev_result TYPE i.
ENDCLASS.
CLASS zcl_foo IMPLEMENTATION.
  METHOD foo.
    CLEAR ev_result.
    ev_result = ev_result + 1.
  ENDMETHOD.
ENDCLASS.
