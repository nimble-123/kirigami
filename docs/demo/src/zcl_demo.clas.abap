CLASS zcl_demo DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS run IMPORTING iv_count TYPE i.
    METHODS reset.
ENDCLASS.

CLASS zcl_demo IMPLEMENTATION.
  METHOD run.
    DATA lv_total TYPE i.
    IF iv_count EQ 0.
      RETURN.
      lv_total = 1.
    ENDIF.
    MOVE iv_count TO lv_total.


    WRITE lv_total.
  ENDMETHOD.
ENDCLASS.
