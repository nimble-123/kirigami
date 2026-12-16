
CLASS lcl_typedescr DEFINITION.
  PUBLIC SECTION.
    CLASS-METHODS describe_by_name
      IMPORTING
        p_name         TYPE any
      RETURNING
        VALUE(p_descr) TYPE REF TO lcl_typedescr
      EXCEPTIONS
        type_not_found.
    CLASS-METHODS describe_by_object_ref
      IMPORTING
        p_ref          TYPE REF TO object
      RETURNING
        VALUE(p_descr) TYPE REF TO lcl_typedescr
      EXCEPTIONS
        reference_is_initial.
    CLASS-METHODS read
      IMPORTING
        iv_key  TYPE string OPTIONAL
      EXCEPTIONS
        not_found
        invalid.
    CLASS-METHODS plain
      IMPORTING
        iv_key        TYPE string OPTIONAL
      RETURNING
        VALUE(rv_val) TYPE string.
    METHODS get_name
      RETURNING
        VALUE(rv_name) TYPE string
      EXCEPTIONS
        no_name.
ENDCLASS.

CLASS lcl_typedescr IMPLEMENTATION.
  METHOD describe_by_name.
  ENDMETHOD.
  METHOD describe_by_object_ref.
  ENDMETHOD.
  METHOD read.
  ENDMETHOD.
  METHOD plain.
  ENDMETHOD.
  METHOD get_name.
  ENDMETHOD.
ENDCLASS.

CLASS lcl_classdescr DEFINITION INHERITING FROM lcl_typedescr.
ENDCLASS.

CLASS lcl_classdescr IMPLEMENTATION.
ENDCLASS.

INTERFACE lif_reader.
  METHODS read
    EXCEPTIONS
      not_found.
ENDINTERFACE.

CLASS lcl_reader DEFINITION.
  PUBLIC SECTION.
    INTERFACES lif_reader.
    METHODS run.
ENDCLASS.

CLASS lcl_reader IMPLEMENTATION.
  METHOD lif_reader~read.
  ENDMETHOD.
  METHOD run.
    DATA lo_descr TYPE REF TO lcl_typedescr.
    lo_descr = lcl_typedescr=>describe_by_object_ref( me ).
  ENDMETHOD.
ENDCLASS.

START-OF-SELECTION.
  DATA lo_type TYPE REF TO lcl_typedescr.
  DATA lo_obj TYPE REF TO object.
  DATA li_reader TYPE REF TO lif_reader.
  DATA lv_name TYPE string.
  DATA lv_fm TYPE string.

  CALL FUNCTION 'Z_READ'
    EXCEPTIONS
      not_found = 1
      OTHERS    = 2.
