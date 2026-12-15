REPORT zfoo.
CALL FUNCTION 'X' EXPORTING a = 1 b = 2.
foo( a = 1 b = bar( c = 1 d = 2 ) ).
foo( EXPORTING a = 1 b = 2 IMPORTING c = d ).
CALL METHOD foo EXPORTING a = 1 b = 2.
RAISE EXCEPTION TYPE cx_foo EXPORTING a = 1 b = 2.
CREATE OBJECT o EXPORTING a = 1 b = 2.
x = NEW zcl( a = 1 b = 2 ).
x = VALUE ty( a = 1 b = 2 ).
foo( a = 1
  b = 2 c = 3 ).
x = NEW zcl( a = 1 b = 2 ).
x = VALUE ty( a = 1 b = 2 ).
x = COND #( WHEN a = 1 THEN 2 ELSE THROW zcx( a = 1 b = 2 ) ).
RAISE EVENT ev EXPORTING a = 1 b = 2.
foo( a = bar( c = 1 d = 2 ) ).
foo( IMPORTING a = b c = d ).
foo( x = substring( val = 1 off = 2 ) ).
