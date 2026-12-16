CLASS lcl DEFINITION.
  PUBLIC SECTION.
    DATA bar TYPE i.
ENDCLASS.
CLASS lcl IMPLEMENTATION.
ENDCLASS.

FORM bar.
  DATA i_parsed TYPE REF TO object.
  DATA(t1) = CAST lcl( i_parsed ).
  WRITE / t1->bar.
  DATA(t2) = CAST lcl( t1 ).
  WRITE / t2->bar.
ENDFORM.

START-OF-SELECTION.
  PERFORM bar.
