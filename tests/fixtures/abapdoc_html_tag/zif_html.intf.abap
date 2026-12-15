"! Header with <fs>
INTERFACE zif_html PUBLIC.
  "! Returns the <name> of the <strong>selected</strong> row, a < b
  "! <p class="shorttext">ok</p> <br/> <html:style> <ul><li>x</li></ul>
  METHODS name RETURNING VALUE(result) TYPE string.
ENDINTERFACE.
