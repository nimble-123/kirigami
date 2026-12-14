REPORT zr.
DATA: BEGIN OF stru,
        field TYPE i,
      END OF structure_not_the_same.
TYPES: BEGIN OF ty_outer,
         a TYPE i,
         BEGIN OF inner,
           b TYPE i,
         END OF inner_x,
       END OF ty_outer.
CONSTANTS: BEGIN OF empty,
           END OF empty.
CLASS-DATA BEGIN OF cls.
CLASS-DATA f TYPE i.
CLASS-DATA END OF CLS.
TYPES: BEGIN OF ENUM color STRUCTURE colors,
         red,
       END OF ENUM colour STRUCTURE colors.
STATICS: BEGIN OF st,
           x TYPE i,
         END OF st.
DATA BEGIN OF COMMON PART cp.
DATA y TYPE i.
DATA END OF COMMON PART other.
