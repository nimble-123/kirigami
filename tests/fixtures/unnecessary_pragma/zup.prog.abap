REPORT zup.
DATA message TYPE string.
DATA c_foo TYPE string.
DATA: BEGIN OF blah ##NEEDED,
        test1 TYPE string,
        test2 TYPE string,
      END OF blah.
START-OF-SELECTION.
  TRY.
      WRITE 'a'.
    CATCH cx_root ##NO_HANDLER.
      RETURN. " it has a handler
  ENDTRY.
  TRY.
      WRITE 'a'.
    CATCH cx_root ##NO_HANDLER.
  ENDTRY.
  TRY.
      WRITE 'a'.
    CATCH cx_root. "#EC NO_HANDLER
      WRITE 'b'.
    CATCH cx_static_check ##NO_HANDLER.
    CATCH cx_dynamic_check.
      WRITE 'c'.
  ENDTRY.
  MESSAGE w125(zbar) WITH c_foo INTO message ##NEEDED ##NO_TEXT.
  MESSAGE w125(zbar) WITH 'x' INTO message ##NO_TEXT.
  WRITE |abc| ##NO_TEXT.
  SELECT SINGLE * FROM tadir INTO @DATA(sdfs) ##SUBRC_OK.
  IF sy-subrc <> 0.
  ENDIF.
  SELECT SINGLE * FROM tadir INTO @DATA(sdfs2) ##SUBRC_OK ##NEEDED.
  WRITE 'x'.
  ##NO_TEXT.
  DATA(lv) = 1 ##NEEDED.
  WRITE lv ##NEEDED.
  ASSIGN lv TO FIELD-SYMBOL(<fs>) ##NEEDED.
