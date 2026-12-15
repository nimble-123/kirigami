REPORT zfoo.
DATA x TYPE string.
DATA y TYPE string.
IF x EQ 'FOO'.
ELSEIF x = 'BAR' OR x = 'MOO'.
ENDIF.
IF x = 'FOO'.
ELSEIF 'BAR' = x.
ELSE.
ENDIF.
IF x = 'FOO'.
ELSEIF y = 'BAR'.
ENDIF.
IF x = 'FOO'.
ELSEIF x = 'BAR' AND y = 'A'.
ENDIF.
IF x = abap_true.
ELSEIF x = abap_false.
ENDIF.
IF x = 'A'.
ELSEIF ( x = 'B' ).
ENDIF.
IF x = 'A'.
ELSEIF x IS INITIAL.
ENDIF.
IF x = 'A'.
ENDIF.
IF x = 'A'.
  IF y = 'A'.
  ELSEIF y = 'B'.
  ENDIF.
ELSEIF NOT x = 'B'.
ENDIF.
IF x = 'A' OR x = 'B'.
ENDIF.
