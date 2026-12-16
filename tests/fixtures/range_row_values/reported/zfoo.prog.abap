TYPES ty_range TYPE RANGE OF string.
DATA lt_range TYPE ty_range.
lt_range = VALUE #( ( sign = 'I' low = `X` )
                    ( sign = 'I' option = 'eq' low = `Y` )
                    ( sign = 'I' option = 'ZZ' low = `Z` ) ).
