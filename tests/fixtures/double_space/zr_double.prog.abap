REPORT zr_double.

DATA  lv_a TYPE i.
DATA lv_b TYPE i.
lv_a = lines(  VALUE string_table( ) ).
lv_b = abs( lv_a  ).
lv_b =  1.
IF lv_a = lv_b.
ENDIF  .
WRITE:  lv_a.
WRITE: lv_b.
CALL METHOD cl_abap_typedescr=>describe_by_data
  EXPORTING  p_data = lv_a.
