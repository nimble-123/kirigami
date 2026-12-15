REPORT zfoo.
DATA x TYPE abap_bool.
DATA y TYPE i.
IF y = 1.
  x = abap_true.
ELSE.
  x = abap_false.
ENDIF.
IF y = 1.
  DATA(z) = abap_false.
ELSE.
  z = abap_true.
ENDIF.
IF y = 1.
  x = abap_true.
ELSE.
  y = 2.
ENDIF.
IF y = 1.
  x = abap_true.
  " comment
ELSE.
  x = abap_false.
ENDIF.
x = COND #( WHEN y = 1 THEN abap_true ELSE abap_false ).
x = COND #( WHEN y = 1 THEN abap_true ).
x = COND #( WHEN y = 1 THEN abap_false ELSE abap_true ).
x = COND #( WHEN y = 1 THEN abap_false ).
