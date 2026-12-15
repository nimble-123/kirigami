REPORT zfoo.
DATA x TYPE i.
IF x = 1.
  RETURN.
ELSE.
  x = 2.
ENDIF.
IF x = 1.
  RETURN.
ELSEIF x = 2.
  RAISE EXCEPTION TYPE cx_static_check.
ELSE.
  x = 3.
ENDIF.
IF x = 1.
  x = 2.
ELSE.
  RETURN.
ENDIF.
IF x = 1.
  RAISE RESUMABLE EXCEPTION TYPE cx_static_check.
ELSE.
  x = 3.
ENDIF.
DO 3 TIMES.
  IF x = 1.
    IF x = 2.
      CONTINUE.
    ELSE.
      EXIT.
    ENDIF.
  ELSE.
    x = 4.
  ENDIF.
ENDDO.
