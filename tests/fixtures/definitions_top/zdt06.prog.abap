REPORT zdt06.
FORM foo.
	STATICS: BEGIN OF ss_cached_client,
				username TYPE string,
			  END OF ss_cached_client.
			  DATA: lv_http_code TYPE i.
ENDFORM.
