REPORT zcase2.
DATA lv_name TYPE zchar30.
CALL FUNCTION 'Z_SET' EXPORTING iv_text = lv_name.
