REPORT zr_ambiguous.
DATA: lt_tab TYPE STANDARD TABLE OF zfoo,
      ls_row TYPE zfoo.
DELETE zfoo FROM ls_row.
MODIFY zfoo FROM ls_row.
DELETE TABLE lt_tab FROM ls_row.
MODIFY TABLE lt_tab FROM ls_row.
DELETE lt_tab.
MODIFY SCREEN.
