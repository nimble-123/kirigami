REPORT zdwe44.
FORM foo USING iv_matnr TYPE string iv_werks TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.

  IF iv_matnr IS NOT INITIAL.
    lv_where = |MATNR = @IV_MATNR|.
  ENDIF.
  IF lv_where IS INITIAL AND iv_werks IS INITIAL.
    WRITE 'nothing'.
  ELSE.
    UPDATE marc SET werks = 'A' WHERE (lv_where).
  ENDIF.
ENDFORM.
