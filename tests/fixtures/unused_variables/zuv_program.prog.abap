REPORT zuv_program.

DATA gv_unused TYPE i.
DATA gv_used TYPE i.
DATA gv_needed TYPE i ##NEEDED.
DATA gv_pseudo TYPE i. "#EC NEEDED
DATA: BEGIN OF gs_unused,
        a TYPE i,
        b TYPE string,
      END OF gs_unused.
TABLES t100.
PARAMETERS p_used TYPE i.
PARAMETERS p_unused TYPE i.
SELECT-OPTIONS s_unused FOR t100-arbgb.

START-OF-SELECTION.
  gv_used = p_used.
  PERFORM run USING gv_used gv_used.

FORM run USING iv_value TYPE i iv_unused TYPE i.
  DATA lv_unused TYPE string.
  DATA: lv_a TYPE i,
        lv_b TYPE i.
  FIELD-SYMBOLS <ls_unused> TYPE any.
  CONSTANTS lc_unused TYPE i VALUE 1.
  lv_a = iv_value.
  WRITE |{ lv_a }|.
  DATA(lv_inline) = 2.
  DATA(lv_read) = 3.
  WRITE lv_read.
  DATA lt_table TYPE STANDARD TABLE OF string WITH EMPTY KEY.
  APPEND `a` TO lt_table.
  DATA(lv_count) = REDUCE i( INIT n = 0 FOR wa IN lt_table NEXT n = n + 1 ).
  WRITE lv_count.
  IF xsdbool( lv_b = 1 ) = abap_true.
    RETURN.
  ENDIF.
ENDFORM.
