REPORT ziail08.
FIELD-SYMBOLS <style> TYPE any.
WHILE lv_flag = abap_true.
  ASSIGN (lv_name) TO <style>.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDWHILE.
