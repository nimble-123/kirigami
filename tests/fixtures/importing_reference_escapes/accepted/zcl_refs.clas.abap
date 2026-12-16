CLASS zcl_refs DEFINITION PUBLIC.
  PUBLIC SECTION.

    DATA mr_row TYPE REF TO data.
    DATA mr_tab TYPE REF TO data.
    METHODS keep IMPORTING it_tab TYPE string_table.
ENDCLASS.
CLASS zcl_refs IMPLEMENTATION.

  METHOD keep.
    GET REFERENCE OF it_tab INTO mr_tab.
    READ TABLE it_tab INDEX 1 ASSIGNING FIELD-SYMBOL(<row>).
    me->mr_row = REF #( <row> ).
  ENDMETHOD.
ENDCLASS.
