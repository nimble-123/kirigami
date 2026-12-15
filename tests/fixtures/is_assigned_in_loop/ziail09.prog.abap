REPORT ziail09.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT cells INTO cell.
  ASSIGN COMPONENT cell-name OF STRUCTURE row TO <style>.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDLOOP.
