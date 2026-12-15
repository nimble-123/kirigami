REPORT zexit.
DATA a TYPE i.
FORM f.
  CHECK a = 1.
  EXIT.
  DO 3 TIMES.
    CHECK a = 2.
    EXIT.
  ENDDO.
  LOOP AT t INTO DATA(w).
    IF a = 1.
      EXIT.
    ENDIF.
  ENDLOOP.
  CHECK a IS NOT INITIAL AND a > 2.
ENDFORM.
