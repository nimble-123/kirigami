REPORT zdwe12.
FORM foo USING iv_matnr TYPE string iv_werks TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.

  DO 1 TIMES.
    lv_where = 'MATNR = 1'.
  ENDDO.
  SELECT * FROM marc WHERE (lv_where) INTO TABLE @rt.
ENDFORM.
