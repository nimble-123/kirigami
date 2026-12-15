REPORT zdt17.
FORM bar.
  WRITE 'sdf'.

  DATA lr_request TYPE REF TO object.

  IF lr_request IS NOT INITIAL.
    DATA(auth) = 2.
  ENDIF.
ENDFORM.
