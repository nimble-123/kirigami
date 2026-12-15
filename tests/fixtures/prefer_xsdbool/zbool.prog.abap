REPORT zbool.
DATA(a) = boolc( 1 = 2 ).
DATA(b) = xsdbool( 1 = 2 ).
DATA(c) = |x| && BOOLC( 1 = 2 ).
IF boolc( 1 = 2 ) = abap_true.
ENDIF.
