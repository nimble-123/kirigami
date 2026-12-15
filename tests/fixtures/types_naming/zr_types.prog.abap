REPORT zr_types.

TYPES ty_good TYPE i.
TYPES bad TYPE i.
TYPES: BEGIN OF ty_struct,
         component TYPE i,
         BEGIN OF nested,
           inner TYPE i,
         END OF nested,
       END OF ty_struct.
TYPES: BEGIN OF struct,
         field TYPE i,
       END OF struct.
TYPES: BEGIN OF ENUM color,
         red,
         green,
       END OF ENUM color.
