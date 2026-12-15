REPORT zr_keyword_case.

data lv_count TYPE i.
DATA lv_Name TYPE string.
DATA lt_keys TYPE TABLE FOR READ IMPORT /dmo/i_travel_u\_Booking.

SELECTION-SCREEN BEGIN OF BLOCK b1 WITH FRAME TITLE text-001.
SELECTION-SCREEN END OF BLOCK b1.

START-OF-SELECTION.
  lv_count = lines( VALUE string_table( ( `a` ) ) ).
  IF lv_count > 0.
    WRITE / lv_count.
  endif.
  WRITE: / 'a', / lv_Name.
  DATA(lv_text) = |{ lv_count NUMBER = USER }|.
  WRITE text-002.
