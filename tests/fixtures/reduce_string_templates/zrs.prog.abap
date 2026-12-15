REPORT zrs.
PARAMETERS p_width TYPE i.
DATA var TYPE string.
START-OF-SELECTION.
  WRITE |{ |sdf| }|.
  WRITE |{ 'sdf' }|.
  WRITE |{ `sdf` }|.
  WRITE |sdfsd| && |sdfds|.
  WRITE |sdfsd| && var.
  DATA(str) = |{ '' WIDTH = p_width PAD = '=' }|.
  str = |a| && var && var.
  str = |a|
    && var.
  str = |a{ |b| && var }c{ 'x' && var }d{ 42 }|.
  str = var && |b| && |c|.
  str = condense( |a| && var ).
  str = |{ condense( |{ 'q' }| ) }|.
  str = |x| && var+1(2).
  str = |x| && cl_abap_char_utilities=>newline.
  str = |{ |a{ 'b' }| }|.
