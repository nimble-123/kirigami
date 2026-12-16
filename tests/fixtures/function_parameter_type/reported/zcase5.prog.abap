REPORT zcase5.
DATA lv_string TYPE string.
CALL FUNCTION 'Z_SET' EXPORTING iv_any = lv_string iv_c = lv_string iv_void = lv_string.
