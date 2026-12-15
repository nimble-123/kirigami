REPORT zsaa.
CLASS lcl DEFINITION.
  PUBLIC SECTION.
    METHODS a IMPORTING lv_name TYPE string.
    METHODS b IMPORTING lv_name TYPE string.
    METHODS c IMPORTING lv_name TYPE string.
    METHODS d IMPORTING lv_name TYPE string.
    DATA ls_data TYPE i.
ENDCLASS.
CLASS lcl IMPLEMENTATION.
  METHOD a.
    FIELD-SYMBOLS <attri> TYPE any.
    DATA tab TYPE STANDARD TABLE OF i WITH EMPTY KEY.
    DATA row TYPE i.
    ASSIGN (lv_name) TO <attri>.
    IF sy-subrc = 0.
    ENDIF.
    ASSIGN (lv_name) TO <attri>.
    IF sy-subrc <> 0.
      RETURN.
    ENDIF.
    ASSIGN (lv_name) TO <attri>.
* comment
    CHECK sy-subrc = 0.
    ASSIGN (lv_name) TO <attri>.
    IF <attri> IS ASSIGNED.
    ENDIF.
    ASSIGN COMPONENT lv_name OF STRUCTURE ls_data TO <attri>.
    IF sy-subrc = 0.
    ENDIF.
    ASSIGN (lv_name) TO <attri>.
    READ TABLE tab INTO row INDEX 1.
    IF sy-subrc = 0.
    ENDIF.
    LOOP AT tab INTO row.
      ASSIGN (lv_name) TO <attri>.
      IF sy-subrc = 0.
      ENDIF.
    ENDLOOP.
  ENDMETHOD.
  METHOD b.
    FIELD-SYMBOLS <attri> TYPE any.
    ASSIGN (lv_name) TO <attri>.
    IF sy-subrc = 0 AND lv_name = abap_true.
    ENDIF.
  ENDMETHOD.
  METHOD c.
    DATA lv_value TYPE i.
    ASSIGN lv_value TO FIELD-SYMBOL(<attri>).
    ASSERT sy-subrc = 0.
    ASSIGN (lv_name) TO <undeclared>.
    IF sy-subrc EQ 0.
    ENDIF.
  ENDMETHOD.
  METHOD d.
    FIELD-SYMBOLS <x> TYPE any.
    IF lv_name = abap_true.
      ASSIGN (lv_name) TO <x>.
    ENDIF.
    IF sy-subrc = 0.
    ENDIF.
    ASSIGN (lv_name) TO <x>.
    IF sy-subrc = 4.
    ENDIF.
  ENDMETHOD.
ENDCLASS.
