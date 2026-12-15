REPORT zpp.
CLASS lcl DEFINITION.
  PUBLIC SECTION.
    METHODS meth
      IMPORTING
        val   TYPE string
        other TYPE i OPTIONAL
          PREFERRED PARAMETER val.
    CLASS-METHODS meth2
      IMPORTING
        val   TYPE string
        other TYPE i DEFAULT 1
          PREFERRED PARAMETER val.
    METHODS meth3
      IMPORTING
        val   TYPE string OPTIONAL
        other TYPE i OPTIONAL
          PREFERRED PARAMETER val.
    METHODS meth4
      IMPORTING
        val   TYPE string DEFAULT 'a'
        other TYPE i DEFAULT 1
          PREFERRED PARAMETER val.
    METHODS meth5
      IMPORTING
        val   TYPE string
        other TYPE i OPTIONAL.
    METHODS meth6
      IMPORTING
        val           TYPE string
        other         TYPE i OPTIONAL
          PREFERRED PARAMETER val
      RETURNING
        VALUE(result) TYPE i.
    METHODS meth7
      IMPORTING
        VALUE(val) TYPE string
        other TYPE i
        third TYPE i DEFAULT 1
          PREFERRED PARAMETER val
      EXPORTING
        ex TYPE i.
ENDCLASS.
CLASS lcl IMPLEMENTATION.
  METHOD meth.
  ENDMETHOD.
  METHOD meth2.
  ENDMETHOD.
  METHOD meth3.
  ENDMETHOD.
  METHOD meth4.
  ENDMETHOD.
  METHOD meth5.
  ENDMETHOD.
  METHOD meth6.
  ENDMETHOD.
  METHOD meth7.
  ENDMETHOD.
ENDCLASS.
