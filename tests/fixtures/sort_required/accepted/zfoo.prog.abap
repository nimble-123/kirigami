TYPES: BEGIN OF ty_row,
         a TYPE c LENGTH 10,
         b TYPE c LENGTH 10,
         c TYPE i,
       END OF ty_row.
TYPES ty_rows TYPE STANDARD TABLE OF ty_row WITH DEFAULT KEY.
DATA gs_row TYPE ty_row.
FORM run.
  DATA lt TYPE ty_rows.
  DATA ls TYPE ty_row.
  APPEND ls TO lt.
  SORT lt BY a b.
  READ TABLE lt INTO ls WITH KEY a = 'X' b = 'Y' BINARY SEARCH.
  READ TABLE lt INTO ls WITH KEY a = 'X' BINARY SEARCH.
ENDFORM.
