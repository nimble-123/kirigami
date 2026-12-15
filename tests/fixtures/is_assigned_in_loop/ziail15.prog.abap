REPORT ziail15.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT outer INTO row.
  UNASSIGN <style>.
  LOOP AT cells INTO cell.
    READ TABLE styles ASSIGNING <style> WITH KEY id = cell-style.
    IF <style> IS ASSIGNED.
    ENDIF.
  ENDLOOP.
ENDLOOP.
