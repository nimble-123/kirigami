REPORT ziail04.
FIELD-SYMBOLS <style> TYPE any.
DO 3 TIMES.
  READ TABLE styles ASSIGNING <style> INDEX sy-index.
  CHECK <style> IS ASSIGNED.
ENDDO.
