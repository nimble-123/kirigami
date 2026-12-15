REPORT zise1.
DATA gv TYPE i.
WRITE 'hello'.
IF gv = 1.
ENDIF.
START-OF-SELECTION.
  WRITE 'x'.
FORM foo.
ENDFORM.
WRITE 'after form'.
