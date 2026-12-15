REPORT zr_rfc.
CALL FUNCTION 'ZRFC'
  DESTINATION lv_dest.
CALL FUNCTION 'ZRFC'
  DESTINATION lv_dest
  EXCEPTIONS
    system_failure        = 1 MESSAGE lv_msg
    communication_failure = 2 MESSAGE lv_msg
    error_message         = 3
    OTHERS                = 4.
CALL FUNCTION 'ZRFC'
  DESTINATION lv_dest
  EXCEPTIONS
    system_failure        = 1 MESSAGE lv_msg
    communication_failure = 2 MESSAGE lv_msg
    OTHERS                = 3.
CALL FUNCTION 'ZLOCAL'.
