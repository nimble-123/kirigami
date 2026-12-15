"!
CLASS zcl_empty DEFINITION PUBLIC.
  PUBLIC SECTION.
    "! Does something
    "! @parameter client |
    "!
    METHODS run IMPORTING client TYPE i.
    "! First
    "!
    "! @parameter client | the client
    METHODS ok IMPORTING client TYPE i.
    "!
    "!
    DATA mv TYPE i.
ENDCLASS.

CLASS zcl_empty IMPLEMENTATION.
  METHOD run.
    "!
    WRITE client.
  ENDMETHOD.
  METHOD ok.
  ENDMETHOD.
ENDCLASS.
