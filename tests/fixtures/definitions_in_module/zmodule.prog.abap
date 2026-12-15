REPORT zmodule.
DATA gv TYPE i.
MODULE init_2000 OUTPUT.
  DATA: lt_field_cat TYPE lvc_t_fcat,
        lv TYPE i.
  TYPES ty TYPE i.
  CONSTANTS c TYPE i VALUE 1.
  DATA BEGIN OF ls.
  DATA a TYPE i.
  DATA END OF ls.
  WRITE 'hello'.
ENDMODULE.
