REPORT zdwe36.
FORM foo USING iv_matnr TYPE string iv_werks TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.

  IF iv_matnr IS NOT INITIAL.
    lv_where = |MATNR = @IV_MATNR|.
  ENDIF.
  IF iv_werks IS INITIAL.
    WRITE 'nothing'.
  ELSEIF lv_where IS NOT INITIAL.
    DELETE FROM marc WHERE (lv_where).
  ENDIF.
ENDFORM.
