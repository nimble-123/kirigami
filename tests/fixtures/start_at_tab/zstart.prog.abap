REPORT zstart.
 WRITE 1.
  WRITE 2.
   DATA a TYPE i. DATA b TYPE i.
TYPES: BEGIN OF ty,
         a TYPE i,
          b TYPE i,
       END OF ty.
TYPES BEGIN OF ty2.
   TYPES c TYPE i.
 TYPES END OF ty2.
DATA: c TYPE i,
     d TYPE i.
IF a = 1.
   WRITE 3.
ENDIF.
