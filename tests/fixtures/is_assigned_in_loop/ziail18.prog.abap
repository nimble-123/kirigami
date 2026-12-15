REPORT ziail18.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT cells INTO cell.
  READ TABLE styles ASSIGNING <style> WITH KEY id = cell-style.
  IF sy-subrc = 0 AND <style> IS ASSIGNED.
  ENDIF.
ENDLOOP.
