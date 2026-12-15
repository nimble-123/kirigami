REPORT ziail11.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT cells INTO cell.
  ASSIGN styles[ id = cell-style ] TO <style>.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDLOOP.
