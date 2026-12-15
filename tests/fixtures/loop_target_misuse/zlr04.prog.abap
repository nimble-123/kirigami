REPORT zlr04.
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
LOOP AT lt_a ASSIGNING <LS_ROW>.
  APPEND ls_other TO lt_b ASSIGNING <ls_row>.
  COLLECT ls_other INTO lt_b ASSIGNING <ls_row>.
  MODIFY TABLE lt_b FROM ls_other ASSIGNING <ls_row>.
ENDLOOP.
