REPORT znot.
DATA: a TYPE i, r TYPE RANGE OF i, t TYPE STANDARD TABLE OF i WITH EMPTY KEY.
IF NOT a IS INITIAL.
ENDIF.
IF NOT a = 1 AND NOT a <> 2 OR NOT a < 3.
ENDIF.
IF NOT a IN r OR NOT a BETWEEN 1 AND 2.
ENDIF.
IF NOT lo->is_valid( ).
ENDIF.
IF NOT ( a = 1 ).
ENDIF.
IF NOT NOT a = 1.
ENDIF.
IF NOT a EQ 1.
ENDIF.
LOOP AT t INTO DATA(w) WHERE table_line IS NOT INITIAL.
ENDLOOP.
DATA(x) = xsdbool( NOT a >= 5 ).
IF NOT line_exists( t[ table_line = 1 ] ).
ENDIF.
