REPORT zfoo.
CLASS lcl DEFINITION.
  PUBLIC SECTION.
    CLASS-DATA gv_x TYPE i.
    CLASS-METHODS cm IMPORTING iv_x TYPE i.
    METHODS m IMPORTING VALUE(iv_a) TYPE abap_bool iv_b TYPE REF TO data
      EXPORTING ev_c TYPE i RETURNING VALUE(rv_x) TYPE string.
    METHODS h FOR EVENT changed OF lcl IMPORTING ev_sender.
    CONSTANTS lc_x TYPE i VALUE 1.
    CONSTANTS: BEGIN OF gc_s, c_a TYPE i VALUE 1, END OF gc_s.
ENDCLASS.
CLASS lcl IMPLEMENTATION.
  METHOD cm.
  ENDMETHOD.
  METHOD m.
    STATICS s_x TYPE i.
    DATA(lv_y) = 1.
    FINAL(lv_z) = 2.
    LOOP AT VALUE string_table( ) ASSIGNING FIELD-SYMBOL(<ls_r>).
    ENDLOOP.
    rv_x = ''.
  ENDMETHOD.
  METHOD h.
  ENDMETHOD.
ENDCLASS.
DATA: BEGIN OF ls_s, a TYPE i, END OF ls_s.
DATA mv_ok TYPE i.
DATA good TYPE i.
FIELD-SYMBOLS <gs_x> TYPE any.
TYPES ty_t TYPE i.
TYPES: BEGIN OF ENUM ty_e, ty_a, END OF ENUM ty_e.
