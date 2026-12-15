REPORT zfa3.
DATA events TYPE i.
events = casting.
DATA casting TYPE i.
ASSIGN casting TO <fs>.
ASSIGN foo TO <fs> CASTING.
ASSIGN casting TO <fs> CASTING TYPE HANDLE casting.
foo = 'CASTING'.
foo = |CASTING|.
METHODS foo IMPORTING VALUE(a) TYPE i VALUE(b) TYPE i.
