CLASS zcl_doc DEFINITION PUBLIC CREATE PUBLIC.
  PUBLIC SECTION.
    INTERFACES zif_doc.
    "! Documented
    METHODS documented.
    METHODS undocumented.
    "!
    METHODS empty_doc.
    "! <p class="shorttext synchronized"></p>
    METHODS empty_tag.
    METHODS
      split_line.
    METHODS constructor.
    METHODS zif_doc~x REDEFINITION.
    CLASS-METHODS: chained_a,
      "! doc
      chained_b.
  PROTECTED SECTION.
    METHODS prot.
ENDCLASS.

CLASS zcl_doc IMPLEMENTATION.
  METHOD documented.
  ENDMETHOD.
  METHOD undocumented.
  ENDMETHOD.
  METHOD empty_doc.
  ENDMETHOD.
  METHOD empty_tag.
  ENDMETHOD.
  METHOD split_line.
  ENDMETHOD.
  METHOD constructor.
  ENDMETHOD.
  METHOD chained_a.
  ENDMETHOD.
  METHOD chained_b.
  ENDMETHOD.
  METHOD prot.
  ENDMETHOD.
ENDCLASS.
