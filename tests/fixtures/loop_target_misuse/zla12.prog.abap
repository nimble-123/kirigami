REPORT zla12.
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
  READ TABLE lt_a ASSIGNING <ls_row> WITH KEY id = 2.
  IF sy-subrc = 0.
    ls_other-text = <ls_row>-text.
  ENDIF.
  IF ls_row-id = 2.
    WRITE <ls_row>-id.
  ENDIF.
ENDFORM.
