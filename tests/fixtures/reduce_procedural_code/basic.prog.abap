REPORT zfoo.
FORM short.
  WRITE 1.
ENDFORM.
FORM long.
  " comment
  DATA lv TYPE i.
  lv = 1.
  lv = 2.
  lv = 3.
  lv = 4.
  WRITE: lv, lv.
  lv = 5.
  lv = 6.
  .
ENDFORM.
FORM exact.
  DATA lv TYPE i.
  lv = 1.
  lv = 2.
  lv = 3.
  lv = 4.
  lv = 5.
  lv = 6.
  lv = 7.
  lv = 8.
ENDFORM.
