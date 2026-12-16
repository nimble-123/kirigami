REPORT zss_program.
CLASS lcl DEFINITION.
  PUBLIC SECTION.
    CLASS-METHODS run RETURNING VALUE(r) TYPE i.
ENDCLASS.
CLASS lcl IMPLEMENTATION.
  METHOD run.
  ENDMETHOD.
ENDCLASS.
START-OF-SELECTION.
  DATA lv TYPE i.
  DATA lt TYPE STANDARD TABLE OF i WITH EMPTY KEY.
  lv = lcl=>run( ).
  IF sy-subrc = 0.
  ENDIF.
  lcl=>run( ).
  " comment
  CHECK sy-subrc = 0.
  lv = lines( lt ).
  IF sy-subrc = 0.
  ENDIF.
  CALL METHOD lcl=>run.
  CASE sy-subrc.
    WHEN 0.
  ENDCASE.
  DATA(lo) = NEW lcl( ).
  ASSERT sy-subrc = 0.
  CALL FUNCTION 'X'.
  IF sy-subrc = 0.
  ENDIF.
  lv = lcl=>run( ).
  IF lv = 0.
  ENDIF.
