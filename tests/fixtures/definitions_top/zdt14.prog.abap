REPORT zdt14.
FORM foo.
  WRITE 'moo'.
  DATA: BEGIN OF ls_foo,
          bar TYPE i,
        END OF ls_foo,
        BEGIN OF ls_bar,
          bar TYPE i,
        END OF ls_bar.
ENDFORM.
