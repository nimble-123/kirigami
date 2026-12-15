REPORT zuta2.
CLASS lcl_prod DEFINITION.
  PUBLIC SECTION.
    METHODS run.
ENDCLASS.
CLASS lcl_prod IMPLEMENTATION.
  METHOD run.
    ASSERT 1 = 1.
    cl_abap_unit_assert=>assert_true( abap_true ).
  ENDMETHOD.
ENDCLASS.
CLASS ltcl_test DEFINITION FINAL FOR TESTING DURATION SHORT RISK LEVEL HARMLESS.
  PRIVATE SECTION.
    DATA mt_rows TYPE string_table.
    METHODS test FOR TESTING.
    METHODS get RETURNING VALUE(r) TYPE i.
ENDCLASS.
CLASS ltcl_test IMPLEMENTATION.
  METHOD test.
    DATA(lv_count) = lines( mt_rows ).
    cl_abap_unit_assert=>assert_equals( act = lv_count exp = lv_count ).
    cl_abap_unit_assert=>assert_equals( act = lv_count exp = 2 ).
    cl_abap_unit_assert=>assert_equals( exp = LV_COUNT act = lv_count msg = 'x' ).
    cl_abap_unit_assert=>assert_equals( act = get( ) exp = get( ) ).
    cl_abap_unit_assert=>assert_equals( act = 'a' exp = 'A' ).
    cl_abap_unit_assert=>assert_equals_float( act = lv_count exp = lv_count ).
    cl_abap_unit_assert=>assert_true( abap_true ).
    cl_abap_unit_assert=>assert_true( act = 'X' ).
    cl_abap_unit_assert=>assert_true( xsdbool( lv_count > 0 ) ).
    cl_abap_unit_assert=>assert_false( abap_false ).
    cl_abap_unit_assert=>assert_false( space ).
    cl_aunit_assert=>assert_false( ' ' ).
    cl_abap_unit_assert=>assert_false( EXPORTING act = '' ).
    CALL METHOD cl_abap_unit_assert=>assert_false EXPORTING act = space.
    CALL METHOD cl_abap_unit_assert=>assert_true( act = abap_true ).
    zcl_other=>assert_true( abap_true ).
    ASSERT lv_count = 2.
  ENDMETHOD.
  METHOD get.
  ENDMETHOD.
ENDCLASS.
