REPORT zcase1.
DATA lv_short TYPE c LENGTH 20.
DATA lv_long TYPE c LENGTH 250.
CALL FUNCTION 'Z_SET' EXPORTING iv_name = lv_short iv_key = lv_long.
