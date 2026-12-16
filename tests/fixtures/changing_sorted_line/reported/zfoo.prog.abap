CLASS lcl DEFINITION.
  PUBLIC SECTION.
    TYPES: BEGIN OF ty_s_sum,
             app TYPE c LENGTH 30,
             cnt TYPE i,
           END OF ty_s_sum.
    TYPES ty_t_sum TYPE SORTED TABLE OF ty_s_sum WITH UNIQUE KEY app.
    CLASS-METHODS add CHANGING cs_sum TYPE ty_s_sum.
    CLASS-METHODS add_cnt CHANGING cv TYPE i.
    CLASS-METHODS show IMPORTING is_sum TYPE ty_s_sum.
    CLASS-METHODS run IMPORTING lv_app TYPE ty_s_sum-app.
    CLASS-DATA gt_sum TYPE ty_t_sum.
ENDCLASS.
CLASS lcl IMPLEMENTATION.
  METHOD add.
  ENDMETHOD.
  METHOD add_cnt.
  ENDMETHOD.
  METHOD show.
  ENDMETHOD.
  METHOD run.
    DATA lt_sum TYPE ty_t_sum.
    READ TABLE lt_sum WITH TABLE KEY app = lv_app ASSIGNING FIELD-SYMBOL(<sum>).
    IF sy-subrc <> 0.
      INSERT VALUE #( app = lv_app ) INTO TABLE lt_sum ASSIGNING <sum>.
    ENDIF.
    add( CHANGING cs_sum = <sum> ).
  ENDMETHOD.
ENDCLASS.
