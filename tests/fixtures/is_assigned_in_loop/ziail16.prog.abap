REPORT ziail16.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT cells INTO cell.
  UNASSIGN <style>.
  READ TABLE styles ASSIGNING <style> WITH KEY id = cell-style.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDLOOP.
