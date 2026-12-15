REPORT zcflb.
DATA lv_text TYPE string.
DATA lv_name TYPE string.
DATA lt_tab TYPE string_table.
FIND ' ' IN lv_text.
FIND ALL OCCURRENCES OF '' IN lv_text.
FIND ALL OCCURRENCES OF space IN TABLE lt_tab.
REPLACE ALL OCCURRENCES OF ' ' IN lv_text WITH ''.
REPLACE FIRST OCCURRENCE OF SUBSTRING '  ' IN lv_text WITH 'x'.
REPLACE ' ' IN lv_text WITH 'x'.
FIND REGEX ' ' IN lv_text.
FIND 'a' IN lv_text.
FIND ` ` IN lv_text.
lv_text = 'Hello ' && lv_name.
lv_text = lv_name && ' world ' && lv_name.
lv_text = lv_name && space.
lv_text &&= 'it''s '.
lv_text = |{ 'abc ' }{ lv_name }{ 'x ' WIDTH = 5 }|.
CONCATENATE 'a ' lv_name INTO lv_text.
CONCATENATE 'a ' lv_name INTO lv_text RESPECTING BLANKS.
CONCATENATE lv_name space INTO lv_text SEPARATED BY ' '.
lv_text = 'ok' && lv_name.
