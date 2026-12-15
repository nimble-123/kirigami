REPORT zr_if_in_if.
DATA lv TYPE i.
IF lv = 1.
  IF lv = 2.
    WRITE lv.
  ENDIF.
ENDIF.
IF lv = 1.
  WRITE lv.
  IF lv = 2.
    WRITE lv.
  ENDIF.
ENDIF.
IF lv = 1.
ELSE.
  IF lv = 2.
    WRITE lv.
  ENDIF.
ENDIF.
