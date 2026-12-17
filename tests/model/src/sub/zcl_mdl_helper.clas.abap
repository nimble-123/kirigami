CLASS zcl_mdl_helper DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS assist.
    CLASS-METHODS only_for_tests.
    METHODS never_called.
ENDCLASS.

CLASS zcl_mdl_helper IMPLEMENTATION.
  METHOD assist.
    LOOP AT VALUE string_table( ( `a` ) ( `b` ) ) INTO DATA(lv_line).
      IF lv_line = `a` OR lv_line = `b` AND lv_line <> `c`.
        CONTINUE.
      ELSEIF lv_line IS INITIAL.
        EXIT.
      ELSE.
        TRY.
            SELECT SINGLE status FROM ztmdl_travel WHERE carrier = @lv_line INTO @DATA(lv_status).
          CATCH cx_sy_open_sql_db.
            RETURN.
        ENDTRY.
      ENDIF.
    ENDLOOP.
  ENDMETHOD.

  METHOD only_for_tests.
  ENDMETHOD.

  METHOD never_called.
    show_something( ).
  ENDMETHOD.
ENDCLASS.
