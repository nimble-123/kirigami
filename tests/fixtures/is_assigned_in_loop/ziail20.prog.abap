REPORT ziail20.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT cells INTO cell.
  ASSIGN cell TO <style>.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDLOOP.
