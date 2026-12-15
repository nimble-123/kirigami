REPORT zdwe19.
FORM foo USING iv_matnr TYPE string iv_werks TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.

  DATA lt_filter TYPE STANDARD TABLE OF string WITH DEFAULT KEY.
  DATA lv_filter TYPE string.
  LOOP AT lt_filter INTO lv_filter.
    IF lv_filter IS NOT INITIAL.
      lv_where = lv_filter.
    ENDIF.
    DELETE FROM marc WHERE (lv_where).
  ENDLOOP.
ENDFORM.
