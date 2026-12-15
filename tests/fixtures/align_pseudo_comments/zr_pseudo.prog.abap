REPORT zr_pseudo.

DATA lv_a TYPE string.
lv_a = 'abc'. "#EC NOTEXT
lv_a = 'abc'.                                               "#EC NOTEXT
lv_a = 'abcdef'.                                     "#EC CI_NOORDER
lv_a = 'a'. " normal comment
