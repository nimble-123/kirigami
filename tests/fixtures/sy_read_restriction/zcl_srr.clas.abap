CLASS zcl_srr DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS run.
ENDCLASS.
CLASS zcl_srr IMPLEMENTATION.
  METHOD run.
    DATA lv TYPE string.
    lv = sy-uname.
    lv = sy-datum.
    lv = sy - uzeit.
    sy-repid = lv.
    IF sy-subrc = 0 AND sy-tcode IS INITIAL.
    ENDIF.
    lv = |{ sy-mandt }{ sy-host }|.
    lv = 'sy-datum'.
    CLEAR sy-tabix.
  ENDMETHOD.
ENDCLASS.
