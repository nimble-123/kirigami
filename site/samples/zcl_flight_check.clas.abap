CLASS zcl_flight_check DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS check IMPORTING is_flight TYPE sflight RETURNING VALUE(rv_ok) TYPE abap_bool.
    METHODS reset.
ENDCLASS.

CLASS zcl_flight_check IMPLEMENTATION.
  METHOD check.
    DATA lv_free TYPE i.
    IF is_flight-seatsmax EQ 0.
      RETURN.
      rv_ok = abap_false.
    ENDIF.
    MOVE is_flight-seatsmax TO lv_free.
    lv_free = lv_free - is_flight-seatsocc - is_flight-seatsocc_b - is_flight-seatsocc_f - is_flight-seatsocc_x.



    rv_ok = xsdbool( lv_free GT 0 ).
  ENDMETHOD.
ENDCLASS.
