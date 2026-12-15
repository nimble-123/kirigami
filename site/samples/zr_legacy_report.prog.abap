REPORT zr_legacy_report.

TABLES sflight.
DATA: gt_flights TYPE STANDARD TABLE OF sflight,
      gs_flight  TYPE sflight,
      gv_count   TYPE i.

PARAMETERS p_carr TYPE s_carr_id DEFAULT 'LH'.

START-OF-SELECTION.
  SELECT * FROM sflight INTO TABLE gt_flights WHERE carrid EQ p_carr.
  LOOP AT gt_flights INTO gs_flight.
    ADD 1 TO gv_count.
    IF gs_flight-seatsocc GE gs_flight-seatsmax.
      WRITE: / gs_flight-connid, 'full'.
    ENDIF.
  ENDLOOP.
  COMPUTE gv_count = gv_count * 1.
  IF gv_count NE 0.
    WRITE: / 'Flights:', gv_count.
  ENDIF.
  PERFORM show.

FORM show.
  WRITE / 'done'.
  EXIT.
  WRITE / 'never'.
ENDFORM.
