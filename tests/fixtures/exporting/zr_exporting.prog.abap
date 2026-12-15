REPORT zr_exporting.
DATA lo TYPE REF TO zcl_foo.
lo->method( EXPORTING iv_a = 1 ).
lo->method( EXPORTING iv_a = 1 IMPORTING ev_b = DATA(lv_b) ).
lo->method( iv_a = 1 ).
