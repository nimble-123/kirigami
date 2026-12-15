REPORT zdbloop.
DATA lt_tab TYPE STANDARD TABLE OF t100.
DATA ls_row TYPE t100.
LOOP AT lt_tab INTO ls_row.
  SELECT SINGLE * FROM t100 INTO @ls_row WHERE msgnr = @ls_row-msgnr.
  MODIFY t100 FROM ls_row.
ENDLOOP.
DO 3 TIMES.
  UPDATE t100 SET text = 'x' WHERE msgnr = '001'.
ENDDO.
WHILE 1 = 2.
  DELETE FROM t100 WHERE msgnr = '001'.
ENDWHILE.
LOOP AT lt_tab INTO ls_row.
  MODIFY lt_tab FROM ls_row INDEX 1.
ENDLOOP.
SELECT * FROM t100 INTO TABLE @lt_tab.
