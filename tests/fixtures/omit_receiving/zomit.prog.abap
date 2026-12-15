REPORT z.
lo->m( EXPORTING a = 1 RECEIVING r = x ).
lo->m( RECEIVING r = x ).
CALL METHOD lo->m EXPORTING a = 1 RECEIVING r = x.
CALL METHOD lo->m( EXPORTING a = 1 RECEIVING r = x ).
lo->m( EXPORTING a = 1 RECEIVING r = x EXCEPTIONS OTHERS = 1 ).
y = lo->n( lo->m( RECEIVING r = x ) ).
lo->m(
  EXPORTING
    a = 1
  RECEIVING
    r = x ).
lo->m( IMPORTING e = y RECEIVING r = x ).
