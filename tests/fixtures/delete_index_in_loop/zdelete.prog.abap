REPORT zdelete.
DATA tab TYPE STANDARD TABLE OF t100 WITH EMPTY KEY.
DATA other LIKE tab.
LOOP AT tab INTO DATA(row).
  IF row-msgnr = '1'.
    DELETE tab INDEX sy-tabix.
  ENDIF.
  DELETE other INDEX sy-tabix.
  READ TABLE tab INDEX 1 INTO row.
  DELETE tab INDEX sy-tabix.
  LOOP AT other INTO row.
  ENDLOOP.
  DELETE tab INDEX 1.
  DELETE tab INDEX sy-tabix.
ENDLOOP.
DELETE tab INDEX sy-tabix.
