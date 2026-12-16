REPORT zut_program.

TYPES ty_unused TYPE i.
TYPES ty_used TYPE i.
TYPES ty_needed TYPE i ##NEEDED.
TYPES: BEGIN OF ty_struct_unused,
         a TYPE i,
       END OF ty_struct_unused.
TYPES source TYPE string.

DATA gv TYPE ty_used.
DATA source TYPE i.

START-OF-SELECTION.
  PERFORM run.
  WRITE: gv, source.

FORM run.
  TYPES ty_local_unused TYPE string.
  TYPES ty_local_used TYPE string.
  DATA lv TYPE ty_local_used.
  WRITE lv.
ENDFORM.
