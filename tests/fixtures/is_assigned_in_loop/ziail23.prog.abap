REPORT ziail23.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT cells INTO cell.
  READ TABLE styles ASSIGNING <style> WITH KEY id = cell-style.
  IF <other> IS ASSIGNED.
  ENDIF.
ENDLOOP.
