REPORT zsta_program.
DATA lt TYPE STANDARD TABLE OF i WITH EMPTY KEY.
DATA lv TYPE i.
FIELD-SYMBOLS <ls> TYPE i.
START-OF-SELECTION.
  READ TABLE lt WITH KEY table_line = 1 TRANSPORTING NO FIELDS.
  lv = sy-tabix.
  READ TABLE lt WITH KEY table_line = 1 TRANSPORTING NO FIELDS.
  IF sy-subrc = 0.
    lv = sy-tabix.
  ENDIF.
  READ TABLE lt ASSIGNING <ls> INDEX 1.
  IF <ls> IS ASSIGNED.
    lv = sy-tabix.
  ENDIF.
  READ TABLE lt INTO DATA(ls) INDEX 1.
  IF lv = 1.
    WRITE / 'a'.
  ELSE.
    lv = sy-tabix.
  ENDIF.
  lv = sy-tabix.
  READ TABLE lt WITH KEY table_line = 1 BINARY SEARCH TRANSPORTING NO FIELDS.
  lv = sy-tabix.
  READ TABLE lt WITH KEY table_line = 1 TRANSPORTING NO FIELDS.
  INSERT 1 INTO lt INDEX sy-tabix.
  READ TABLE lt WITH KEY table_line = 1 TRANSPORTING NO FIELDS.
  APPEND 1 TO lt.
  lv = sy-tabix.
