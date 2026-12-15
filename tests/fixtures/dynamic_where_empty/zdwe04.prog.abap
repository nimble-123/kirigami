REPORT zdwe04.
FORM foo USING iv_matnr TYPE string iv_werks TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.

  IF iv_matnr IS NOT INITIAL.
    lv_where = |MATNR = @IV_MATNR|.
  ENDIF.
  DATA lv_c TYPE cursor.
  OPEN CURSOR @lv_c FOR SELECT * FROM marc WHERE (lv_where).
ENDFORM.
