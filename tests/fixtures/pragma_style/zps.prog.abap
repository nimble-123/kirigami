REPORT zps.
##NO_TEXT.
DATA field ##NO_TEXT TYPE i.
DATA field2 TYPE i ##NO_TEXT.
DATA eee.
DATA foo ##Needed.
DATA bar ##needed.
DATA sdf ##NEEDED.
DATA ##NEEDED: a1 TYPE i, a2 TYPE i.
DATA: b1 TYPE i ##needed, b2 ##NEEDED TYPE i.
WRITE ##no_text 'a' ##Other.
WRITE 'b' ##NO_TEXT ##needed.
