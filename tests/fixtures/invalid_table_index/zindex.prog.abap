REPORT zindex.
DATA lt TYPE STANDARD TABLE OF t100 WITH EMPTY KEY.
DATA(first) = lt[ 0 ].
DATA(second) = lt[ 1 ].
READ TABLE lt INDEX 0 INTO DATA(ls).
READ TABLE lt INDEX 1 INTO ls.
DATA(third) = lt[ msgnr = 0 ].
