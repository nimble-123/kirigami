REPORT zdwe11.
FORM foo USING iv_matnr TYPE string iv_werks TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.

  DATA lt_where TYPE STANDARD TABLE OF string WITH DEFAULT KEY.
  DATA lt_filter TYPE STANDARD TABLE OF string WITH DEFAULT KEY.
  DATA lv_filter TYPE string.
  LOOP AT lt_filter INTO lv_filter.
    APPEND lv_filter TO lt_where.
  ENDLOOP.
  SELECT * FROM marc WHERE (lt_where) INTO TABLE @rt.
ENDFORM.
