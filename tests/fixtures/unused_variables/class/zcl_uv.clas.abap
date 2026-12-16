CLASS zcl_uv DEFINITION PUBLIC.
  PUBLIC SECTION.
    DATA mv_public TYPE i.
    METHODS run
      IMPORTING
        iv_used   TYPE i
        iv_unused TYPE i
      RETURNING
        VALUE(rv_result) TYPE i.
    METHODS get
      RETURNING
        VALUE(rv_value) TYPE i.
    METHODS on_event FOR EVENT sapevent OF cl_gui_html_viewer IMPORTING action.
  PRIVATE SECTION.
    DATA mv_private TYPE i.
    DATA mv_unused TYPE i.
    CONSTANTS c_unused TYPE i VALUE 1.
    CONSTANTS c_used TYPE i VALUE 2.
ENDCLASS.

CLASS zcl_uv IMPLEMENTATION.
  METHOD run.
    rv_result = iv_used + me->mv_private + c_used.
  ENDMETHOD.

  METHOD get.
    RETURN 42.
  ENDMETHOD.

  METHOD on_event.
    RETURN.
  ENDMETHOD.
ENDCLASS.
