REPORT zmdl_report.

PARAMETERS p_tab TYPE tabname.

DEFINE _log.
  WRITE &1.
END-OF-DEFINITION.

START-OF-SELECTION.
  _log 'start'.
  PERFORM select_rows USING p_tab.
  DATA(lv_fm) = `Z_MDL_` && p_tab.
  CALL FUNCTION lv_fm.
  SUBMIT zmdl_other AND RETURN.
  DATA broken TYPE.

FORM select_rows USING pv_table TYPE tabname.
  DATA lv_name TYPE tabname.
  lv_name = pv_table.
  DELETE FROM (lv_name).
ENDFORM.
