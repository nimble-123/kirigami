REPORT zr_locals.

DATA global TYPE i.

FORM locals.
  DATA lv_good TYPE i.
  DATA bad TYPE i.
  DATA: BEGIN OF ls_good,
          component TYPE i,
          BEGIN OF nested,
            inner TYPE i,
          END OF nested,
        END OF ls_good.
  DATA: BEGIN OF struct,
          field TYPE i,
        END OF struct.
  CONSTANTS lc_good TYPE i VALUE 1.
  CONSTANTS limit TYPE i VALUE 2.
  CONSTANTS: BEGIN OF values,
               one TYPE i VALUE 1,
             END OF values.
  FIELD-SYMBOLS <lv_good> TYPE i.
  FIELD-SYMBOLS <row> TYPE i.
  DATA(inline) = 1.
  FINAL(lv_final) = 2.
  DATA(lv_inline) = 3.
  DATA itab TYPE STANDARD TABLE OF i WITH EMPTY KEY.
  LOOP AT itab ASSIGNING FIELD-SYMBOL(<line>).
  ENDLOOP.
ENDFORM.
