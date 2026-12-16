REPORT zfsna_program.
TYPES ty TYPE STANDARD TABLE OF i WITH EMPTY KEY.
FORM run USING types TYPE ty.
  FIELD-SYMBOLS <type> TYPE i.
  FIELD-SYMBOLS <attr> TYPE i.
  FIELD-SYMBOLS <other> TYPE i.
  DATA lv TYPE i.
  LOOP AT types ASSIGNING <type>.
    CLEAR <attr>.
    lv = <attr>.
  ENDLOOP.
  IF <other> IS ASSIGNED.
  ENDIF.
  UNASSIGN <other>.
ENDFORM.
FORM second USING types TYPE ty.
  FIELD-SYMBOLS <a> TYPE i.
  FIELD-SYMBOLS <b> TYPE i.
  FIELD-SYMBOLS <c> TYPE i.
  DATA lt TYPE ty.
  ASSIGN types[ 1 ] TO <a>.
  lt = VALUE #( FOR <b> IN types ( <b> ) ).
  WRITE <c>.
ENDFORM.
