REPORT zyo2.
IF 0 <> sy-subrc.
ENDIF.
IF sy-subrc <> 0.
ENDIF.
IF a = b + 1.
ENDIF.
IF a + 1 = b.
ENDIF.
IF 'X' = lv_flag.
ENDIF.
IF 'a b' CS lv.
ENDIF.
IF abap_true = lo->m( ).
ENDIF.
IF 1 = lines( lt ).
ENDIF.
IF a IS INITIAL.
ENDIF.
x = xsdbool( 0 = a ).
LOOP AT lt INTO ls WHERE 0 = a.
ENDLOOP.
SELECT * FROM t INTO TABLE @lt WHERE 1 = a.
IF 'x' = |a { b } c|.
ENDIF.
WHILE 0 < lines( lt ).
ENDWHILE.
IF a = 'X' AND 2 = b.
ENDIF.
