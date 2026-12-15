REPORT zfoo.
DATA b TYPE string.
DATA x TYPE string.
x = 'a' && b && |c|.
x = b && b.
x = `a` && b.
x = concat( a = 'a' && b ).
WRITE / x && 'x'.
IF x = 'a' && b.
ENDIF.
x = 'a|b' && b && '{'.
x = 'a  ' && b && `c  ` && |d\|e|.
x = 'a' && |{ b }|.
