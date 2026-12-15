REPORT zlr08.
TYPES: BEGIN OF ty_row,
         id   TYPE i,
         text TYPE string,
       END OF ty_row.
DATA lt_a TYPE STANDARD TABLE OF ty_row WITH DEFAULT KEY.
DATA lt_b TYPE STANDARD TABLE OF ty_row WITH DEFAULT KEY.
DATA ls_row TYPE ty_row.
DATA ls_other TYPE ty_row.
DATA lr_row TYPE REF TO ty_row.
DATA lt_texts TYPE STANDARD TABLE OF string WITH DEFAULT KEY.
FIELD-SYMBOLS <ls_row> TYPE ty_row.
FIELD-SYMBOLS <ls_other> TYPE ty_row.
LOOP AT lt_a ASSIGNING <ls_row>.
  ASSIGN ls_other TO <ls_other>.
  UNASSIGN <ls_other>.
  READ TABLE lt_b ASSIGNING <ls_other> INDEX 1.
  INSERT ls_other INTO TABLE lt_b ASSIGNING FIELD-SYMBOL(<ls_new>).
ENDLOOP.
