REPORT zdwe24.
FORM foo USING iv_matnr TYPE string iv_werks TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.

  lv_where = |MATNR = @IV_MATNR|.
  IF iv_werks IS NOT INITIAL.
    lv_where = |{ lv_where } AND WERKS = @IV_WERKS|.
  ENDIF.
  SELECT * FROM marc WHERE (lv_where) INTO TABLE @rt.
ENDFORM.
