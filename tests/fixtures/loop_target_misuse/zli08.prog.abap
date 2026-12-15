REPORT zli08.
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
FORM foo.
  FIELD-SYMBOLS <ls_a> TYPE any.
  DATA lr_data TYPE REF TO data.
  CREATE DATA lr_data TYPE ty_row.
  ASSIGN lr_data->* TO <ls_a>.
  LOOP AT lt_a INTO <ls_a>.
  ENDLOOP.
ENDFORM.
