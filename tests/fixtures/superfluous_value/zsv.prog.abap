REPORT zsv.
TYPES: BEGIN OF ty_msg,
         msgno TYPE i,
       END OF ty_msg.
DATA message_table TYPE STANDARD TABLE OF ty_msg WITH EMPTY KEY.
DATA msgno TYPE i.
DATA(message_entry) = VALUE #( message_table[ msgno = msgno ] ).
DATA(message_entry2) = message_table[ msgno = msgno ].
DATA(entry3) = VALUE ty_msg( msgno = 1 ).
DATA(entry4) = VALUE #( message_table[ 1 ] OPTIONAL ).
DATA(entry5) = VALUE #( msgno ).
message_entry = VALUE #( message_table[ 1 ] ).
FINAL(entry6) = VALUE #( message_table[ 1 ] ).
DATA(entry7) = VALUE #( message_table[ 1 ] DEFAULT message_entry ).
