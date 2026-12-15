REPORT zid.
IF foo = bar.
  WRITE 'bar'.
  WRITE 'world'.
ELSE.
  WRITE 'foo'.
  WRITE 'world'.
ENDIF.
IF a = b.
  CLEAR x.
  WRITE 'a'.
ELSE.
  CLEAR x.
ENDIF.
IF a = b.
  WRITE: 'a', 'b'.
ELSE.
  WRITE 'a'.
ENDIF.
IF a = b.
  WRITE 'a'.
ELSE.
  WRITE: 'a', 'b'.
ENDIF.
IF a = b.
  CLEAR x.
ELSEIF c = d.
  CLEAR x.
ELSE.
  CLEAR x.
ENDIF.
IF a = b.
  CLEAR x.
ELSEIF c = d.
  CLEAR y.
ELSE.
  CLEAR x.
ENDIF.
IF a = b.
ELSE.
  CLEAR x.
ENDIF.
IF a = b.
  IF c = d.
    WRITE 'x'.
  ENDIF.
ELSE.
  IF c = d.
    WRITE 'x'.
  ENDIF.
ENDIF.
IF a = b.
  clear x.
ELSE.
  CLEAR x.
ENDIF.
IF a = b.
  WRITE 'x'.
  " comment
ELSE.
  " other
  WRITE 'x'.
ENDIF.
IF a = b.
  WRITE 'x' .
ELSE.
  WRITE 'x'.
ENDIF.
IF a = b.
  CLEAR x.
ELSEIF c = d.
ELSE.
  CLEAR x.
ENDIF.
IF a = b.
  CLEAR x.
ELSE.
  WRITE: 'y', 'x'.
  CLEAR x.
ENDIF.
