REPORT zcatch.
TRY.
    something( ).
  CATCH zcx_something INTO DATA(lv_exc).
    RAISE EXCEPTION lv_exc.
ENDTRY.
DATA lx TYPE REF TO cx_root.
TRY.
    something( ).
  CATCH zcx_something INTO lx.
    RAISE EXCEPTION lx.
  CATCH zcx_other INTO lx.
    WRITE 'x'.
    RAISE EXCEPTION lx.
  CATCH zcx_third INTO DATA(lx3).
    RAISE EXCEPTION TYPE zcx_wrap EXPORTING previous = lx3.
ENDTRY.
