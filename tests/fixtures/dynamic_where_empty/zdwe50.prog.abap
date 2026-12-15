REPORT zdwe50.
FORM foo USING iv_matnr TYPE string iv_werks TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.

  SELECT * FROM marc WHERE matnr = @iv_matnr INTO TABLE @rt.
ENDFORM.
