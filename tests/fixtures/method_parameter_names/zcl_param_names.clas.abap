CLASS zcl_param_names DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS good
      IMPORTING iv_a TYPE i
      EXPORTING ev_b TYPE i
      CHANGING cv_c TYPE i
      RETURNING VALUE(rv_d) TYPE i.
    METHODS bad
      IMPORTING a TYPE i
                !b TYPE i
      EXPORTING c TYPE i
      CHANGING d TYPE i
      RETURNING VALUE(result) TYPE i.
    METHODS on_event FOR EVENT changed OF zcl_param_names IMPORTING sender.
    EVENTS changed.
ENDCLASS.

CLASS zcl_param_names IMPLEMENTATION.
  METHOD good.
  ENDMETHOD.
  METHOD bad.
  ENDMETHOD.
  METHOD on_event.
  ENDMETHOD.
ENDCLASS.
