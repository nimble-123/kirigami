CLASS zcl_mdl_base DEFINITION PUBLIC ABSTRACT CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS describe RETURNING VALUE(rv_text) TYPE string.
    METHODS show.
ENDCLASS.

CLASS zcl_mdl_base IMPLEMENTATION.
  METHOD describe.
    rv_text = `base`.
  ENDMETHOD.

  METHOD show.
    DATA(lv_text) = describe( ).
    WRITE lv_text.
  ENDMETHOD.
ENDCLASS.
