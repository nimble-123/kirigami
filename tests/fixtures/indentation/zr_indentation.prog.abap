REPORT zr_indentation.
CLASS lcl DEFINITION.
PUBLIC SECTION.
    METHODS run.
ENDCLASS.
CLASS lcl IMPLEMENTATION.
  METHOD run.
    DATA lv TYPE i.
    TRY.
        lv = 1.
      CATCH cx_root.
      lv = 2.
    ENDTRY.
    IF lv = 1. lv = 2. ENDIF.
    CASE lv.
      WHEN 1.
        WRITE lv.
    ENDCASE.
  ENDMETHOD.
ENDCLASS.
