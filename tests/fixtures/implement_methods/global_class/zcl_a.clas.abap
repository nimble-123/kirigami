CLASS zcl_a DEFINITION PUBLIC CREATE PUBLIC.
  PUBLIC SECTION.
    INTERFACES zif_a.
    INTERFACES zif_unknown.
    INTERFACES if_sap_standard.
    ALIASES via_alias FOR zif_a~via_alias.
ENDCLASS.

CLASS zcl_a IMPLEMENTATION.
  METHOD zif_a~run.
  ENDMETHOD.
  METHOD via_alias.
  ENDMETHOD.
  METHOD zif_b~go.
  ENDMETHOD.
ENDCLASS.
