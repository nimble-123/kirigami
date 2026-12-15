REPORT ziail05.
FIELD-SYMBOLS <style> TYPE any.
WITH +tmp AS ( SELECT mandt FROM t000 ) SELECT * FROM +tmp INTO @DATA(row).
  READ TABLE styles ASSIGNING <style> WITH KEY id = row-mandt.
  IF <style> IS ASSIGNED.
  ENDIF.
ENDWITH.
