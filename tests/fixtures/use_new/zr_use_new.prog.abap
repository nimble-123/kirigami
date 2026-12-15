REPORT zr_use_new.
DATA lo TYPE REF TO zcl_foo.
CREATE OBJECT lo.
CREATE OBJECT lo EXPORTING iv_a = 1.
CREATE OBJECT lo TYPE (lv_dynamic).
lo = NEW #( ).
