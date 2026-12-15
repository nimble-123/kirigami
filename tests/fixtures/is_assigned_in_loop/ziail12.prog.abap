REPORT ziail12.
LOOP AT cells INTO cell.
  READ TABLE styles ASSIGNING FIELD-SYMBOL(<style>) WITH KEY id = cell-style.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDLOOP.
