REPORT zun.
DATA lt_rows TYPE STANDARD TABLE OF i WITH EMPTY KEY.
START-OF-SELECTION.
  LOOP AT lt_rows INTO DATA(ls_row).
    IF ls_row IS INITIAL.
      CONTINUE.
    ENDIF.
    WRITE ls_row.
    CONTINUE.
  ENDLOOP.
  DO 3 TIMES.
    IF sy-index = 1.
      WRITE 'a'.
      CONTINUE.
    ELSEIF sy-index = 2.
      CONTINUE.
    ELSE.
      CASE sy-index.
        WHEN 3.
          CONTINUE.
        WHEN OTHERS.
          CONTINUE.
      ENDCASE.
    ENDIF.
  ENDDO.
  WHILE sy-index < 3.
    TRY.
        CONTINUE.
      CATCH cx_root.
    ENDTRY.
  ENDWHILE.
  LOOP AT lt_rows INTO ls_row.
    CONTINUE.
    " trailing comment
  ENDLOOP.
  LOOP AT lt_rows INTO ls_row.
    AT FIRST.
      CONTINUE.
    ENDAT.
  ENDLOOP.
  DO 2 TIMES.
    CONTINUE.
    WRITE 'x'.
  ENDDO.
