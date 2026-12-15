REPORT ziail21.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT cells INTO cell.
  READ TABLE styles ASSIGNING <style> WITH KEY id = cell-style.
ENDLOOP.
IF <style> IS ASSIGNED.
ENDIF.
