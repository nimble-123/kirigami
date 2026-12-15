REPORT ziail07.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT SCREEN.
  READ TABLE styles ASSIGNING <style> WITH KEY id = screen-name.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDLOOP.
