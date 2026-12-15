REPORT zpr.
START-OF-SELECTION.
  RAISE EXCEPTION TYPE zcx_error
    EXPORTING text = 'hello world'.
  RAISE EXCEPTION TYPE zcx_error EXPORTING text = lv_text.
  RAISE EXCEPTION TYPE zcx_error EXPORTING previous = lx_error TEXT = lv_text.
  RAISE RESUMABLE EXCEPTION TYPE zcx_error EXPORTING text = 'hello world'.
  RAISE EXCEPTION NEW zcx_error( text = 'hello world' ).
  RAISE EXCEPTION NEW zcx_error( 'hello world' ).
  RAISE EXCEPTION TYPE zcx_error.
  RAISE EXCEPTION TYPE zcx_error EXPORTING value = 'hello' previous = lx_error.
  RAISE EXCEPTION TYPE zcx_error EXPORTING texts = lt_texts.
  RAISE EXCEPTION TYPE zcx_error EXPORTING textid = zcx_error=>foo.
  RAISE EXCEPTION NEW zcx_error( TEXTID = zcx_error=>foo ).
  RAISE EXCEPTION TYPE zcx_error MESSAGE e001(zclass) EXPORTING textid = zcx_error=>foo.
  RAISE EXCEPTION TYPE zcx_error USING MESSAGE.
  RAISE not_found.
  RAISE EXCEPTION TYPE zcx_other EXPORTING text = 'hello world'.
  RAISE EXCEPTION NEW #( textid = zcx_error=>foo ).
  RAISE EXCEPTION TYPE zcx_error EXPORTING text = message.
  RAISE EXCEPTION lx_error.
