//! The built-in functions of ABAP.

/// The names of the built-in functions, sorted, in upper case.
pub const FUNCTIONS: &[&str] = &[
    "ABS",
    "ACOS",
    "ASIN",
    "ATAN",
    "BOOLC",
    "BOOLX",
    "CEIL",
    "CHARLEN",
    "CHAR_OFF",
    "CMAX",
    "CMIN",
    "CONCAT_LINES_OF",
    "CONDENSE",
    "CONTAINS",
    "CONTAINS_ANY_NOT_OF",
    "CONTAINS_ANY_OF",
    "COS",
    "COSH",
    "COUNT",
    "COUNT_ANY_NOT_OF",
    "COUNT_ANY_OF",
    "DBMAXLEN",
    "DISTANCE",
    "ESCAPE",
    "EXP",
    "FIND",
    "FIND_ANY_NOT_OF",
    "FIND_ANY_OF",
    "FIND_END",
    "FLOOR",
    "FRAC",
    "FROM_MIXED",
    "INSERT",
    "IPOW",
    "LINES",
    "LINE_EXISTS",
    "LINE_INDEX",
    "LOG",
    "LOG10",
    "MATCH",
    "MATCHES",
    "NMAX",
    "NMIN",
    "NUMOFCHAR",
    "REPEAT",
    "REPLACE",
    "RESCALE",
    "REVERSE",
    "ROUND",
    "SEGMENT",
    "SHIFT_LEFT",
    "SHIFT_RIGHT",
    "SIGN",
    "SIN",
    "SINH",
    "SQRT",
    "STRLEN",
    "SUBSTRING",
    "SUBSTRING_AFTER",
    "SUBSTRING_BEFORE",
    "SUBSTRING_FROM",
    "SUBSTRING_TO",
    "TAN",
    "TANH",
    "TO_LOWER",
    "TO_MIXED",
    "TO_UPPER",
    "TRANSLATE",
    "TRUNC",
    "UTCLONG_ADD",
    "UTCLONG_CURRENT",
    "UTCLONG_DIFF",
    "XSDBOOL",
    "XSTRLEN",
];

/// Whether `name` (any case) names a built-in function.
pub fn is_function(name: &str) -> bool {
    FUNCTIONS
        .binary_search(&name.to_ascii_uppercase().as_str())
        .is_ok()
}

/// The default importing parameter of built-in functions with exactly one
/// mandatory parameter, sorted by function name.
const DEFAULT_PARAMETERS: &[(&str, &str)] = &[
    ("ABS", "VAL"),
    ("ACOS", "VAL"),
    ("ASIN", "VAL"),
    ("ATAN", "VAL"),
    ("BOOLC", "VAL"),
    ("BOOLX", "BOOL"),
    ("CEIL", "VAL"),
    ("CHARLEN", "VAL"),
    ("CONCAT_LINES_OF", "TABLE"),
    ("CONDENSE", "VAL"),
    ("CONTAINS", "VAL"),
    ("CONTAINS_ANY_NOT_OF", "VAL"),
    ("CONTAINS_ANY_OF", "VAL"),
    ("COS", "VAL"),
    ("COSH", "VAL"),
    ("COUNT", "VAL"),
    ("COUNT_ANY_NOT_OF", "VAL"),
    ("COUNT_ANY_OF", "VAL"),
    ("DBMAXLEN", "VAL"),
    ("EXP", "VAL"),
    ("FIND", "VAL"),
    ("FIND_ANY_NOT_OF", "VAL"),
    ("FIND_ANY_OF", "VAL"),
    ("FIND_END", "VAL"),
    ("FLOOR", "VAL"),
    ("FRAC", "VAL"),
    ("FROM_MIXED", "VAL"),
    ("LINES", "VAL"),
    ("LINE_EXISTS", "VAL"),
    ("LINE_INDEX", "VAL"),
    ("LOG", "VAL"),
    ("LOG10", "VAL"),
    ("MATCH", "VAL"),
    ("MATCHES", "VAL"),
    ("NUMOFCHAR", "VAL"),
    ("RESCALE", "VAL"),
    ("REVERSE", "VAL"),
    ("ROUND", "VAL"),
    ("SHIFT_LEFT", "VAL"),
    ("SHIFT_RIGHT", "VAL"),
    ("SIGN", "VAL"),
    ("SIN", "VAL"),
    ("SINH", "VAL"),
    ("SQRT", "VAL"),
    ("STRLEN", "VAL"),
    ("SUBSTRING", "VAL"),
    ("SUBSTRING_AFTER", "VAL"),
    ("SUBSTRING_BEFORE", "VAL"),
    ("SUBSTRING_FROM", "VAL"),
    ("SUBSTRING_TO", "VAL"),
    ("TAN", "VAL"),
    ("TANH", "VAL"),
    ("TO_LOWER", "VAL"),
    ("TO_MIXED", "VAL"),
    ("TO_UPPER", "VAL"),
    ("TRUNC", "VAL"),
    ("UTCLONG_ADD", "VAL"),
    ("XSDBOOL", "VAL"),
    ("XSTRLEN", "VAL"),
];

/// The default importing parameter of a built-in function, if it has
/// exactly one mandatory parameter.
pub fn default_parameter(function: &str) -> Option<&'static str> {
    let upper = function.to_ascii_uppercase();
    DEFAULT_PARAMETERS
        .binary_search_by(|(f, _)| (*f).cmp(upper.as_str()))
        .ok()
        .map(|i| DEFAULT_PARAMETERS[i].1)
}

#[cfg(test)]
mod tests {
    #[test]
    fn default_parameters_are_sorted() {
        assert!(
            super::DEFAULT_PARAMETERS
                .windows(2)
                .all(|w| w[0].0 < w[1].0)
        );
        assert_eq!(super::default_parameter("to_upper"), Some("VAL"));
    }
}
