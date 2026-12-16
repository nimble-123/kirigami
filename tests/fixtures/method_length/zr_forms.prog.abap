REPORT zr.
FORM empty.
ENDFORM.
FORM ok.
  WRITE 'x'.
ENDFORM.
FORM macro.
  DEFINE twice.
    WRITE &1.
    WRITE &1.
  END-OF-DEFINITION.
  twice 1.
ENDFORM.
