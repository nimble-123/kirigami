FUNCTION z_fm_names.
*"----------------------------------------------------------------------
*"*"Local Interface:
*"  IMPORTING
*"     VALUE(IV_GOOD) TYPE  I
*"     VALUE(INPUT) TYPE  I
*"  EXPORTING
*"     VALUE(RESULT) TYPE  I
*"  TABLES
*"      LINES STRUCTURE  TLINE
*"----------------------------------------------------------------------
  result = iv_good + input.
ENDFUNCTION.
