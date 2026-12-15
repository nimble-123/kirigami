REPORT zsm.
DATA lt TYPE STANDARD TABLE OF i WITH EMPTY KEY.
DATA lv TYPE i.
DATA lo TYPE REF TO object.
START-OF-SELECTION.
  sy-uname = 2.
  sy = sy.
  sy-subrc = 0.
  sy-tvar0 = 'A'.
  CLEAR: sy-msgty, lv.
  DESCRIBE TABLE lt LINES sy-dbcnt.
  CALL FUNCTION 'Z_X' EXPORTING iv = sy-msgv2 IMPORTING ev = sy-msgv1.
  CALL METHOD lo->('M') IMPORTING ev = sy-msgv3.
  MOVE 1 TO sy-index.
  ADD 1 TO sy-index.
  APPEND lv TO lt.
  lv = sy-subrc.
  WRITE sy-datum TO lv.
  CONCATENATE 'a' 'b' INTO sy-msgv4.
  READ TABLE lt INTO sy-tabix INDEX 1.
  ls-sy = 1.
