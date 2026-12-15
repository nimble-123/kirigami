REPORT zr_single_param.

CLASS lcl DEFINITION.
  PUBLIC SECTION.
    CLASS-METHODS run IMPORTING iv TYPE i OPTIONAL RETURNING VALUE(rv) TYPE i.
    CLASS-METHODS two IMPORTING a TYPE i b TYPE i RETURNING VALUE(rv) TYPE i.
ENDCLASS.

CLASS lcl IMPLEMENTATION.
  METHOD run.
    rv = iv.
  ENDMETHOD.
  METHOD two.
    rv = a + b.
  ENDMETHOD.
ENDCLASS.

START-OF-SELECTION.
  DATA(lv_a) = lcl=>run(
    2 ).
  DATA(lv_b) = lcl=>run(
    iv = 3 ).
  lcl=>run(
    EXPORTING
      iv = 4 ).
  DATA(lv_c) = lcl=>two(
    a = 1
    b = 2 ).
  DATA(lv_d) = lcl=>run( lcl=>run(
    5 ) ).
  DATA(lv_e) = lcl=>run( lcl=>two( a = 1
                                   b = 2 ) ).
  DATA(lv_f) = lcl=>run( 6 ).
  DATA(lv_g) = lcl=>run(
    VALUE #( ) ).
