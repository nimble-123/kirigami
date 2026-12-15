REPORT ziail06.
FIELD-SYMBOLS <style> TYPE any.
PROVIDE FIELDS * FROM cells INTO cell VALID flag BOUNDS lower AND upper BETWEEN 1 AND 9.
  READ TABLE styles ASSIGNING <style> WITH KEY id = cell-style.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDPROVIDE.
