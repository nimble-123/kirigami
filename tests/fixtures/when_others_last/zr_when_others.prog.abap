REPORT zr_when_others.
DATA lv TYPE i.
CASE lv.
  WHEN OTHERS.
    WRITE lv.
  WHEN 1.
    WRITE lv.
ENDCASE.
CASE lv.
  WHEN 1.
    WRITE lv.
  WHEN OTHERS.
    WRITE lv.
ENDCASE.
