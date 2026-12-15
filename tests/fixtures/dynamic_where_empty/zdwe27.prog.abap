REPORT zdwe27.
FORM foo USING iv_matnr TYPE string iv_werks TYPE string.
  DATA lv_where TYPE string.
  DATA rt TYPE STANDARD TABLE OF marc WITH DEFAULT KEY.

  IF iv_matnr IS NOT INITIAL.
    lv_where = 'MATNR = 1'.
  ELSEIF iv_werks IS NOT INITIAL.
    lv_where = 'WERKS = 1'.
  ELSE.
    lv_where = 'MANDT = SY-MANDT'.
  ENDIF.
  SELECT * FROM marc WHERE (lv_where) INTO TABLE @rt.
ENDFORM.
