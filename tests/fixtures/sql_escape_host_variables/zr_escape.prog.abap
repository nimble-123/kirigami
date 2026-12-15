REPORT zr_escape.
SELECT * FROM ztab WHERE a = lv_a AND b IN lt_r AND c BETWEEN lv_1 AND lv_2 AND d = 'x' AND e = zcl=>c AND f = ls-f INTO TABLE lt_t.
SELECT * FROM ztab FOR ALL ENTRIES IN lt_x WHERE a = lt_x-a INTO CORRESPONDING FIELDS OF TABLE lt_t.
INSERT ztab FROM TABLE lt_t.
MODIFY ztab FROM ls_t.
UPDATE ztab SET a = lv_a WHERE b = lv_b.
INSERT INTO ztab VALUES ls_t.
SELECT SINGLE a FROM ztab WHERE a = @lv_a INTO (lv_x).
