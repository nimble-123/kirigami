REPORT ziail14.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT cells INTO cell.
  READ TABLE styles ASSIGNING <style> WITH KEY id = cell-style.
  LOOP AT other INTO row.
  ENDLOOP.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDLOOP.
