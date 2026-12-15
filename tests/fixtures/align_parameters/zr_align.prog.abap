REPORT zr_align.

CLASS lcl DEFINITION.
  PUBLIC SECTION.
    CLASS-METHODS two IMPORTING moo TYPE i param TYPE i RETURNING VALUE(rv) TYPE i.
ENDCLASS.

CLASS lcl IMPLEMENTATION.
  METHOD two.
    rv = moo + param.
  ENDMETHOD.
ENDCLASS.

TYPES: BEGIN OF ty_s,
         foo TYPE i,
         moo TYPE i,
       END OF ty_s.

START-OF-SELECTION.
  DATA(lv_a) = lcl=>two( moo = 1
    param = 1 ).
  DATA(lv_b) = lcl=>two( moo   = 1
                         param = 1 ).
  DATA(lv_c) = lcl=>two( moo = 1 param = 1 ).
  DATA(ls_a) = VALUE ty_s(
      foo = 1
          moo = 2 ).
  DATA(ls_b) = VALUE ty_s( LET x = 1 IN
                           foo  = x
                           moo  = 2 ).
  CALL FUNCTION 'FOOBAR'
    EXPORTING
      foo = 2
      parameter = 3
    EXCEPTIONS
      OTHERS = 1.
  CALL FUNCTION 'FOOBAR'
    EXPORTING
      foo       = 2
      parameter = 3.
