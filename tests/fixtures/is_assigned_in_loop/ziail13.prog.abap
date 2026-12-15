REPORT ziail13.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT cells INTO cell.
  IF cell-style IS NOT INITIAL.
    READ TABLE styles ASSIGNING <style> WITH KEY id = cell-style.
  ENDIF.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDLOOP.
