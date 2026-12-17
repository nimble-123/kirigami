CLASS zcl_mdl_service DEFINITION PUBLIC INHERITING FROM zcl_mdl_base FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    INTERFACES if_oo_adt_classrun.
    INTERFACES zif_mdl_api.
    METHODS run IMPORTING iv_carrier TYPE string.
    METHODS describe REDEFINITION.
ENDCLASS.

CLASS zcl_mdl_service IMPLEMENTATION.
  METHOD if_oo_adt_classrun~main.
    DATA lo_api TYPE REF TO zif_mdl_api.
    DATA lo_helper TYPE REF TO zcl_mdl_helper.
    lo_api = NEW zcl_mdl_service( ).
    lo_api->read( `T000` ).
    CREATE OBJECT lo_helper.
    lo_helper->assist( ).
    run( `LH` ).
  ENDMETHOD.

  METHOD zif_mdl_api~read.
    " the table name comes from the caller
    SELECT * FROM (iv_table) INTO TABLE @DATA(lt_rows).
    SELECT mandt FROM t000 INTO TABLE @DATA(lt_clients).
  ENDMETHOD.

  METHOD run.
    DATA lv_dest TYPE rfcdest.
    AUTHORITY-CHECK OBJECT 'S_CARRID' ID 'CARRID' FIELD iv_carrier ID 'ACTVT' FIELD '02'.
    IF sy-subrc <> 0 AND iv_carrier IS NOT INITIAL.
      RETURN.
    ENDIF.
    UPDATE ztmdl_travel SET status = 'X' WHERE carrier = iv_carrier.
    CALL FUNCTION 'Z_MDL_LOCAL'.
    CALL FUNCTION 'Z_MDL_RFC' DESTINATION lv_dest.
    CALL TRANSACTION 'SU01' WITH AUTHORITY-CHECK.
  ENDMETHOD.

  METHOD describe.
    rv_text = `service`.
  ENDMETHOD.
ENDCLASS.
