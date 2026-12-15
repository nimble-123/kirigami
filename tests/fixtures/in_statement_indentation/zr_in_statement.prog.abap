REPORT zr_in_statement.

FORM f.
  IF 1 = 1 AND
    2 = 2.
    WRITE 'hello' &&
    'world'.
  ENDIF.
  IF 1 = 1 AND
      2 = 2.
    WRITE 'hello' &&
      'world'.
  ENDIF.
  DATA: a TYPE i,
  b TYPE i.
  a = 1
.
  LOOP AT sy-datum INTO a
     WHERE a = 1.
  ENDLOOP.
ENDFORM.
