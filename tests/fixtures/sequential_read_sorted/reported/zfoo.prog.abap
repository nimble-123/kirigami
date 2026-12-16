TYPES: BEGIN OF ty_node,
         path     TYPE string,
         name     TYPE string,
         type     TYPE string,
         children TYPE i,
       END OF ty_node.
TYPES ty_nodes TYPE SORTED TABLE OF ty_node WITH UNIQUE KEY path name.
DATA mt_tree TYPE ty_nodes.
DATA ls_node TYPE ty_node.
DATA lv TYPE string.
DELETE mt_tree WHERE path CP lv.
