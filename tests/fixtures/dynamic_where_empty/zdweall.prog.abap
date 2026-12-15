REPORT zdweall.
FORM foo USING iv_matnr TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.
  DATA lv_c TYPE cursor.
  IF iv_matnr IS NOT INITIAL.
    lv_where = |MATNR = @IV_MATNR|.
  ENDIF.
  SELECT * FROM marc WHERE (lv_where) INTO TABLE @rt.
  OPEN CURSOR @lv_c FOR SELECT * FROM marc WHERE (lv_where).
  DELETE FROM marc WHERE (lv_where).
  UPDATE mara SET werks = 'A' WHERE (lv_where).
  MODIFY marc FROM ( SELECT * FROM mara WHERE (lv_where) ).
  SELECT * FROM mara WHERE (lv_where) INTO TABLE @rt UP TO 10 ROWS.
ENDFORM.
