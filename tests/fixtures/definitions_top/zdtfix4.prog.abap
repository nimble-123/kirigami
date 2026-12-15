REPORT zdtfix4.
FORM foo.
  TYPES:
      BEGIN OF my_structure,
        my_first_element TYPE string,
      END OF my_structure.
  WRITE 'moo'.
DATA temp109 TYPE my_structure.
ENDFORM.
