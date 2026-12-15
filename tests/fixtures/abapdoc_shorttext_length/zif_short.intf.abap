INTERFACE zif_short PUBLIC.
  "! <p class="shorttext synchronized">Returns the name of the selected row in the table of the view</p>
  METHODS name RETURNING VALUE(result) TYPE string.
  "! <p class="shorttext synchronized">Returns the name of the selected row</p>
  METHODS ok RETURNING VALUE(result) TYPE string.
  "! <p class="shorttext">A text that spans
  "! several lines and is longer than sixty characters in total</p>
  METHODS multi.
  "! <p class="shorttext">&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;&lt;</p>
  METHODS entities.
ENDINTERFACE.
