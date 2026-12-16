REPORT zcase4.
DATA lv_name TYPE zchar30.
DATA lv_c30 TYPE c LENGTH 30.
DATA lv_key TYPE ztab-field1.
DATA lv_string TYPE string.
CALL FUNCTION 'Z_SET'
  EXPORTING
    iv_name = lv_c30
    iv_key  = lv_key
    iv_text = lv_string
  IMPORTING
    ev_name = lv_name
  CHANGING
    cv_name = lv_c30.
CALL FUNCTION 'z_set' EXPORTING iv_name = 'ABC' iv_key = 'KEY' iv_text = 'text'.
