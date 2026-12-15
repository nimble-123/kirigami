REPORT zdt07.
FORM foo.
	TYPES: BEGIN OF lty_color_line,
			color TYPE lvc_t_scol.
			INCLUDE TYPE gty_status.
	TYPES: END OF lty_color_line.
ENDFORM.
