CLASS zcl_interface_method DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    INTERFACES zif_demo_msg.
ENDCLASS.

CLASS zcl_interface_method IMPLEMENTATION.
  METHOD zif_demo_msg~run.
    DATA lv_a TYPE i.
    IF lv_a = 1. ENDIF.
    IF lv_a = 2. ENDIF.
    IF lv_a = 3. ENDIF.
    IF lv_a = 4. ENDIF.
    IF lv_a = 5. ENDIF.
    IF lv_a = 6. ENDIF.
  ENDMETHOD.
ENDCLASS.
