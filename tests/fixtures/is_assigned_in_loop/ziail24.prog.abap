REPORT ziail24.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT cells INTO cell.
  READ TABLE styles INTO style WITH KEY id = cell-style.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDLOOP.
