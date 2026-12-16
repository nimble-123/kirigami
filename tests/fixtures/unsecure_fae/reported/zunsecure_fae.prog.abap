
  DATA lt_list TYPE STANDARD TABLE OF voided WITH EMPTY KEY.
  SELECT * FROM voided INTO TABLE @DATA(bar)
    FOR ALL ENTRIES IN @lt_list
    WHERE field = @lt_list-field.
