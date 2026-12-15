CLASS zcl_cur DEFINITION PUBLIC CREATE PUBLIC.
  PUBLIC SECTION.
    TYPES ty TYPE i.
    CLASS-DATA value TYPE zcl_cur=>ty.
    CLASS-METHODS helper RETURNING VALUE(result) TYPE zcl_cur=>ty.
    METHODS run.
    METHODS shadow IMPORTING value TYPE i.
    METHODS handler FOR EVENT changed OF zcl_cur IMPORTING sender.
    EVENTS changed.
ENDCLASS.

CLASS zcl_cur IMPLEMENTATION.
  METHOD helper.
    result = zcl_cur=>value.
  ENDMETHOD.
  METHOD run.
    zcl_cur=>helper( ).
    me->run( ).
    DATA(x) = me->shadow.
    WRITE 'zcl_cur=>x'.
  ENDMETHOD.
  METHOD shadow.
    zcl_cur=>value = value.
    DATA(helper) = 1.
    zcl_cur=>helper( ).
  ENDMETHOD.
  METHOD handler.
    me->run( ).
  ENDMETHOD.
ENDCLASS.
