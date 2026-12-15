REPORT ziail19.
FIELD-SYMBOLS <style> TYPE any.
READ TABLE styles ASSIGNING <style> WITH KEY id = cell-style.
IF <style> IS ASSIGNED.
ENDIF.
