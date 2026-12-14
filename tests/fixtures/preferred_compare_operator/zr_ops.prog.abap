REPORT zr.
IF a EQ b OR a >< c OR a ne d OR a =< e.
ENDIF.
IF a = b AND a <> c AND a BETWEEN 1 AND 2 AND a IS INITIAL.
ENDIF.
SELECT * FROM t WHERE a GT 1 AND b LE @x INTO TABLE @DATA(r).
DATA(ok) = xsdbool( a GE b ).
LOOP AT itab INTO DATA(row) WHERE f LT 3.
ENDLOOP.
