CLASS zcl_len DEFINITION PUBLIC.
  PUBLIC SECTION.
    METHODS empty.
    METHODS short.
    METHODS long.
ENDCLASS.

CLASS zcl_len IMPLEMENTATION.
  METHOD empty.
    " only a comment
  ENDMETHOD.

  METHOD short.
    DATA: a TYPE i,
          b TYPE i.
    a = b.
  ENDMETHOD.

  METHOD long.
    DATA: a TYPE i,
          b TYPE i.
    IF a = b.
      a = 1.
    ELSE.
      b = 2.
    ENDIF.
  ENDMETHOD.
ENDCLASS.
