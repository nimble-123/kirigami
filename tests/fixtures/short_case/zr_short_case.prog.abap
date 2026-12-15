REPORT zr_short_case.
DATA lv TYPE i.
CASE lv.
  WHEN 1.
    WRITE lv.
ENDCASE.
CASE lv.
  WHEN 1.
    WRITE lv.
  WHEN 2.
    WRITE lv.
ENDCASE.
CASE lv.
  WHEN OTHERS.
ENDCASE.
