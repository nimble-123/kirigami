REPORT zr.
FORM a.
  RETURN.
  WRITE 'unreachable'.
  WRITE 'reported once'.
ENDFORM.
FORM b.
  IF 1 = 1.
    RAISE EXCEPTION TYPE cx_sy_zerodivide.
  ELSE.
    EXIT.
  ENDIF.
  LOOP AT itab INTO DATA(row).
    CONTINUE.
  ENDLOOP.
  CASE x.
    WHEN 1.
      RETURN.
    WHEN OTHERS.
      CHECK x = 2.
      WRITE 'reachable after CHECK'.
  ENDCASE.
  RAISE RESUMABLE EXCEPTION TYPE zcx_resumable.
  WRITE 'reachable after RAISE RESUMABLE'.
  SUBMIT zother AND RETURN.
  WRITE 'reachable after SUBMIT AND RETURN'.
  LEAVE TO LIST-PROCESSING.
  WRITE 'reachable'.
  LEAVE PROGRAM.
  DATA: a TYPE i,
        b TYPE i.
ENDFORM.
