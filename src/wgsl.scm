[(line_comment) (block_comment)] @comment
[(float_literal) (int_literal)] @number
(bool_literal) @constant
["fn" "var" "let" "override" "struct" "return" "if" "else" "while" "loop"
 "for" "break" "continue" "continuing" "switch" "case" "default" "discard"
 "enable" "bitcast" (address_space) (access_mode)] @keyword
((identifier) @keyword (#match? @keyword "^(const|alias|const_assert|requires|diagnostic)$"))
(ERROR . (identifier) @keyword (#match? @keyword "^(name|input|output)$"))
(ERROR . (identifier) @_mark . (identifier) . (identifier) @constructor (#match? @_mark "^(input|output)$"))
(ERROR ["f32" "i32" "bool" "array"] @constructor)
(ERROR ["true" "false"] @constant)
(attribute "@" @keyword . (identifier) @keyword)
(function_declaration name: (identifier) @function)
(struct_declaration name: (identifier) @constructor)
(variable_identifier_declaration type: (type_declaration) @constructor)
(function_return_type_declaration (type_declaration) @constructor)
(type_constructor_or_function_call_expression (type_declaration) @function)
(composite_value_decomposition_expression accessor: (identifier) @property)
["+" "-" "*" "/" "%" "=" "==" "!=" "<" ">" "<=" ">=" "&&" "||" "!" "->"
 "<<" ">>" "&" "|" "^" "~" "+=" "-=" "*=" "/=" "++" "--"] @operator
["." ":" "," ";" "(" ")" "{" "}" "[" "]"] @punctuation
