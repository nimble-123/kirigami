CLASS zcl_refs DEFINITION PUBLIC.
  PUBLIC SECTION.

    METHODS component_of
      IMPORTING node          TYPE any
                name          TYPE string
      RETURNING VALUE(result) TYPE REF TO data.
ENDCLASS.
CLASS zcl_refs IMPLEMENTATION.

  METHOD component_of.
    ASSIGN COMPONENT name OF STRUCTURE node TO FIELD-SYMBOL(<component>).
    IF sy-subrc = 0.
      result = REF #( <component> ).
    ENDIF.
  ENDMETHOD.
ENDCLASS.
