REPORT zmp_program.
DATA: a TYPE i, b TYPE i, c TYPE i, d TYPE i, x TYPE i, w TYPE i.
DATA t TYPE STANDARD TABLE OF i WITH EMPTY KEY.
DATA lv_a TYPE i.
DATA lv_b TYPE abap_bool.
IF ( a IS INITIAL ).
ENDIF.
IF a = b AND ( c = d AND x = w ).
ENDIF.
IF a = b AND ( c = d OR x = w ).
ENDIF.
IF a = b OR ( c = d AND x = w ).
ENDIF.
IF NOT ( a = b ).
ENDIF.
IF ( a ) = b.
ENDIF.
IF ( a + b ) * c = d.
ENDIF.
x = a * ( b ).
x = ( a ) + b.
x = a + ( b ) * c.
x = ( ( a ) ).
x = ( -1 ).
x = ( lines( t ) ).
LOOP AT t INTO w WHERE ( table_line = 1 ).
ENDLOOP.
SELECT SINGLE a FROM t000 INTO (lv_a) WHERE ( mandt = '1' ).
lv_b = xsdbool( ( a <> b ) ).
lv_b = xsdbool( a = b AND ( c = d AND x = w ) ).
WHILE ( a = b AND c = d ) AND x = w.
ENDWHILE.
