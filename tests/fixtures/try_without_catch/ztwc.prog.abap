REPORT ztwc.
START-OF-SELECTION.
  TRY.
      WRITE 'hello world'.
  ENDTRY.
  TRY.
      WRITE 'a'.
    CATCH cx_root.
  ENDTRY.
  TRY.
      WRITE 'b'.
    CLEANUP.
  ENDTRY.
  TRY.
      TRY.
          WRITE 'c'.
      ENDTRY.
    CATCH cx_root.
  ENDTRY.
  IF 1 = 1.
    TRY.
        TRY.
            WRITE 'd'.
        ENDTRY.
    ENDTRY.
  ENDIF.
