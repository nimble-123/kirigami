REPORT zfoo.
DATA lt TYPE STANDARD TABLE OF i.
DATA(top) = 1.
IF top = 1.
  DATA(a) = 2.
  IF a = 2.
    DATA(b) = 3.
  ENDIF.
ENDIF.
LOOP AT lt INTO DATA(row).
ENDLOOP.
LOOP AT lt ASSIGNING FIELD-SYMBOL(<fs>).
ENDLOOP.
DO 2 TIMES.
  FINAL(c) = 1.
ENDDO.
WHILE top = 2.
  DATA(d) = 1.
ENDWHILE.
CASE top.
  WHEN 1.
    DATA(e) = 1.
ENDCASE.
TRY.
    DATA(f) = 1.
  CATCH cx_root.
ENDTRY.
