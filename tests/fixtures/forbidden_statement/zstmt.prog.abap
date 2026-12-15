REPORT zstmt.
DATA items TYPE STANDARD TABLE OF i WITH EMPTY KEY.
DATA item TYPE i.
READ TABLE items INDEX 1 INTO item.
item = items[ 1 ].
CALL METHOD: a, b.
