REPORT zdtfix5.
FORM foo.
  WRITE 'moo'.
  DATA: BEGIN OF ls_foo,
          bar TYPE i,
        END OF ls_foo.
ENDFORM.
