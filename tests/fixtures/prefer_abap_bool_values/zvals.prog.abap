REPORT zvals.
DATA flag TYPE abap_bool.
DATA other TYPE c LENGTH 1.
FIELD-SYMBOLS <fs> TYPE abap_bool.
flag = 'X'.
flag = ' '.
flag = abap_true.
other = 'X'.
<fs> = 'X'.
flag = COND #( WHEN other = 'A' THEN 'X' ELSE ' ' ).
flag = SWITCH #( other WHEN 'A' THEN 'X' WHEN 'B' THEN ' ' ELSE abap_false ).
flag = xsdbool( other = 'X' ).
IF flag = 'X'.
ELSEIF ' ' = flag OR other = 'X'.
ENDIF.
IF flag = abap_true AND NOT flag = 'X'.
ENDIF.
