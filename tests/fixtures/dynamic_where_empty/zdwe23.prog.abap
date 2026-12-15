REPORT zdwe23.
FORM foo USING iv_matnr TYPE string iv_werks TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.

  lv_where = 'MATNR = 1'.
  SELECT * FROM marc WHERE (lv_where) INTO TABLE @rt.
ENDFORM.
