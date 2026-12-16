REPORT zcase3.
DATA lv_string TYPE string.
CALL FUNCTION 'Z_SET' IMPORTING ev_name = lv_string CHANGING cv_name = lv_string.
