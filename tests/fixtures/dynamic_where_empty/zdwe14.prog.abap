REPORT zdwe14.
FORM foo USING iv_matnr TYPE string iv_werks TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.

  TRY.
      lv_where = 'MATNR = 1'.
    CATCH cx_root.
  ENDTRY.
  SELECT * FROM marc WHERE (lv_where) INTO TABLE @rt.
ENDFORM.
