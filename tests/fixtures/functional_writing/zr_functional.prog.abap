REPORT zr_functional.
DATA lo TYPE REF TO zcl_foo.
CALL METHOD lo->method.
CALL METHOD lo->method EXPORTING iv_a = 1.
CALL METHOD (lv_dynamic).
lo->method( ).
