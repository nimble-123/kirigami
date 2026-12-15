REPORT zoverlap.
DATA lv_message TYPE string.
CALL FUNCTION 'SOMETHING'
  EXCEPTIONS
    system_failure        = 1 MESSAGE lv_message
    communication_failure = 1 MESSAGE lv_message
    resource_failure      = 1
    OTHERS                = 1.
CALL FUNCTION 'SOMETHING'
  EXCEPTIONS
    system_failure        = 1
    communication_failure = 2
    OTHERS                = 3.
CALL METHOD foo EXCEPTIONS a = 1 b = 2 c = 2.
foo( EXCEPTIONS a = 4 b = 4 ).
