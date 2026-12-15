REPORT zyo3.
DATA rv TYPE c.
DATA lv TYPE i.
DATA lt TYPE STANDARD TABLE OF i.
rv = boolc( lv = lines( lt ) ).
IF lv IN get_range( ) AND lv IS INITIAL.
ENDIF.
