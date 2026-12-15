CLASS zcl_params DEFINITION PUBLIC.
  PUBLIC SECTION.
    "! @parameter iv_bar | Bar
    "! @parameter iv_foo | Foo
    "! @parameter !iv_foo | again
    "! @parameter rv_res | result
    METHODS foo IMPORTING iv_foo TYPE i RETURNING VALUE(rv_res) TYPE i.
    "! @parameter sender | sender
    "! @parameter other | other
    METHODS on FOR EVENT changed OF zcl_params IMPORTING sender.
    "! @parameter iv_x | not documented for this method

    METHODS bar IMPORTING iv_y TYPE i.
    METHODS:
      "! @parameter a | A
      "! @parameter b | B
      chained IMPORTING a TYPE i,
      "! @parameter c | C
      second EXPORTING d TYPE i.
    "! @parameter ct_tab | Table
    CLASS-METHODS stat CHANGING ct_tab TYPE string_table.
ENDCLASS.

CLASS zcl_params IMPLEMENTATION.
  METHOD foo.
  ENDMETHOD.
  METHOD on.
  ENDMETHOD.
  METHOD bar.
  ENDMETHOD.
  METHOD chained.
  ENDMETHOD.
  METHOD second.
  ENDMETHOD.
  METHOD stat.
  ENDMETHOD.
ENDCLASS.
