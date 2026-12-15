REPORT zmandt.
SELECT * FROM zdep CLIENT SPECIFIED WHERE mandt = @sy-mandt INTO TABLE @DATA(dep).
SELECT * FROM zindep WHERE mandt = @sy-mandt INTO TABLE @DATA(indep).
SELECT * FROM t000 WHERE mandt = @sy-mandt INTO TABLE @DATA(clients).
SELECT a~key FROM zindep AS a INNER JOIN zdep AS b ON a~key = b~key WHERE b~mandt = '001' INTO TABLE @DATA(joined).
SELECT a~key FROM zindep AS a INNER JOIN zdep AS b ON a~key = b~key WHERE a~mandt = '001' INTO TABLE @DATA(joined2).
SELECT * FROM zunknown WHERE key = @sy-mandt INTO TABLE @DATA(other).
DELETE FROM zdep USING CLIENT '001' WHERE key = 'x'.
SELECT * FROM zdep USING ALL CLIENTS INTO TABLE @DATA(all).
SELECT mandt FROM zdep INTO TABLE @DATA(fields).
