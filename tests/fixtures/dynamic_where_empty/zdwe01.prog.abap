REPORT zdwe01.
FORM foo USING iv_matnr TYPE string iv_werks TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.

  IF iv_matnr IS NOT INITIAL.
    lv_where = |MATNR = @IV_MATNR|.
  ENDIF.
  IF iv_werks IS NOT INITIAL.
    lv_where = |{ lv_where }{ COND #( WHEN lv_where IS NOT INITIAL THEN ` AND ` ) }WERKS = @IV_WERKS|.
  ENDIF.
  SELECT * FROM marc WHERE (lv_where) INTO TABLE @rt.
ENDFORM.
