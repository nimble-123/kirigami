REPORT ziail10.
FIELD-SYMBOLS <style> TYPE any.
LOOP AT refs INTO ref.
  ASSIGN ref->* TO <style>.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDLOOP.
