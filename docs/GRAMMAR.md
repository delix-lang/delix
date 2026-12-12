# Delix 1.0 — Formal Grammar (EBNF)

Notation: `A B` sequence, `A | B` choice, `[ A ]` optional, `{ A }` zero or more,
`( A )` grouping, `'x'` literal token, `UPPER` token class produced by the lexer.
`NL` is the `Newline` token. `{ NL }` means "any number of newlines".
Square brackets that are *part of Delix* are written `'['` and `']'`.

## 1. Lexical grammar (implemented by `delix-lexer`)

```
INT        = digits | '0x' hexdigits | '0b' bindigits        (underscores allowed between digits)
DECIMAL    = digits '.' digits [ exponent ] | digits exponent
QUANTITY   = ( INT | DECIMAL ) ( 'px' | 'ms' | 's' | 'pct' | 'deg' )
COLOR      = '#' ( 3 | 4 | 6 | 8 hex digits )
STRING     = '"' { char | escape | '{' expr-source '}' } '"'
           | '"""' { char | escape | '{' expr-source '}' } '"""'
IDENT      = ( letter | '_' ) { letter | digit | '_' | U+200C }
VAR        = '$' IDENT
COMMAND    = '!' IDENT
KEYWORD    = 'and' | 'or' | 'not' | 'in' | 'is' | 'true' | 'false' | 'none'
           | 'me' | 'base' | 'when' | 'as' | 'of' | 'with'
DOC        = '///' text-to-end-of-line
COMMENT    = '//' text-to-end-of-line | '/*' ... '*/'          (block comments nest)
```

Operators and punctuation:

```
( ) [ ] { }  , : . .. ..= @ ~ ? ?? ?.
+ - * / % **  += -= *= /=  == != < > <= >=  <- -> => |> =
```

Newline rules: see "قواعد دقیق Lexer" at the end of `SPEC.md`.

`expr-source` inside a string is lexed and parsed separately as an `expr`.

## 2. Program structure

```
file        = { NL } { top-item { NL } } EOF
top-item    = use-stmt | app | declaration | statement

use-stmt    = '!use' ( path | STRING )
path        = IDENT { '.' IDENT }

app         = '!app' '(' STRING ')' block
window      = '!window' '(' STRING ')' { prop } block

block       = '[' { NL } { stmt { NL } } ']'
```

## 3. Statements

```
stmt        = doc* ( declaration | simple-stmt )
simple-stmt = var-decl | assign | if-stmt | loop-stmt | match-stmt | try-stmt
            | give | stop | skip | fail | wait-stmt | spawn | timer
            | window | open-close | element | expr-stmt

var-decl    = [ '!fixed' | '!live' ] VAR [ ':' type ] '<-' expr
assign      = target ( '<-' | '+=' | '-=' | '*=' | '/=' ) expr
target      = VAR { '.' IDENT | '[' expr ']' | '~' IDENT } | 'me' '.' IDENT { ... }

if-stmt     = '?' '(' expr ')' block { '?elif' '(' expr ')' block } [ '?else' block ]
```

> `?elif` and `?else` are lexed as `Question` followed by `Ident("elif")` / `Ident("else")`
> with no space between; the parser combines them.

```
loop-stmt   = '!repeat' '(' expr ')' block
            | '!while' '(' expr ')' block
            | '!each' '(' VAR [ ',' VAR ] 'in' expr ')' block
stop        = '!stop'
skip        = '!skip'
give        = '!give' [ expr ]
fail        = '!fail' expr
try-stmt    = '!try' block { '!catch' '(' VAR ':' type ')' block } [ '!finally' block ]
spawn       = '!spawn' block
timer       = ( '!after' | '!every' ) '(' expr ')' block
wait-stmt   = '!wait' expr
open-close  = ( '!open' | '!close' ) '(' STRING ')'
expr-stmt   = expr
```

### Match

```
match-expr  = '!match' expr '[' { NL } { arm { NL } } ']'
match-stmt  = match-expr
arm         = pattern [ 'when' expr ] '=>' ( expr | block )
pattern     = '_'
            | literal
            | literal ( '..' | '..=' ) literal
            | VAR
            | type-name VAR
            | IDENT [ '(' [ pattern { ',' pattern } ] ')' ]
            | '(' pattern { ',' pattern } ')'
```

## 4. Declarations

```
declaration = task | thing | rule | record | choice | part | style | theme

modifiers   = { 'hidden' | 'shared' | 'over' | 'async' }

task        = modifiers '!task' IDENT [ generics ] [ params ] [ '->' type ] ( block | NL )
generics    = '<' IDENT { ',' IDENT } '>'
params      = '(' [ param { ',' param } ] ')'
param       = [ '...' ] VAR [ ':' type ] [ '=' expr ]

thing       = '!thing' IDENT [ generics ] [ ':' type-name { ',' type-name } ] '[' { member } ']'
member      = modifiers ( field | task | init )
field       = VAR [ ':' type ] [ '<-' expr ]
init        = '!init' params block

rule        = '!rule' IDENT '[' { task-signature } ']'
task-signature = '!task' IDENT [ params ] [ '->' type ]

record      = '!record' IDENT '(' param { ',' param } ')'
choice      = '!choice' IDENT '[' { variant { NL } } ']'
variant     = IDENT [ '(' param { ',' param } ')' ]

part        = '!part' IDENT params block
style       = '!style' IDENT '[' { prop { NL } } ']'
theme       = '!theme' IDENT '[' { var-decl { NL } } ']'
```

> A task without a body (rule signatures, abstract members) ends at the newline.

## 5. Types

```
type        = type-name [ '<' type { ',' type } '>' ] [ '?' ]
type-name   = IDENT { '.' IDENT }
```

Built-in names: `count decimal word flag shade group list map none any`.

## 6. Expressions (lowest to highest precedence)

```
expr        = ternary
ternary     = pipe [ '?' expr ':' expr ]
pipe        = coalesce { '|>' coalesce }
coalesce    = or { '??' or }                       (right associative)
or          = and { 'or' and }
and         = not { 'and' not }
not         = [ 'not' ] comparison
comparison  = range [ ( '==' | '!=' | '<' | '>' | '<=' | '>=' | 'in' | 'is' type ) range ]
range       = additive [ ( '..' | '..=' ) additive ]
additive    = term { ( '+' | '-' ) term }
term        = power { ( '*' | '/' | '%' | 'div' ) power }
power       = unary [ '**' power ]                 (right associative)
unary       = ( '-' | '!wait' ) unary | postfix
postfix     = primary { call | index | member | safe-member | 'with' '(' named-args ')' }
call        = '(' [ arg { ',' arg } ] ')'
arg         = [ IDENT ':' ] expr
index       = '[' expr ']'                         (no space before '[')
member      = '.' IDENT
safe-member = '?.' IDENT
```

```
primary     = INT | DECIMAL | QUANTITY | COLOR | STRING
            | 'true' | 'false' | 'none' | 'me' | 'base'
            | VAR | IDENT
            | '(' expr { ',' expr } ')'            (group when it has a comma)
            | '{' [ expr { ',' expr } ] '}'        (list)
            | '{' ':' '}'                          (empty map)
            | '{' map-entry { ',' map-entry } '}'  (map)
            | lambda
            | '!new' type-name call
            | '!call' postfix call
            | '!to' '(' type ',' expr ')'
            | command-call
            | match-expr
map-entry   = expr ':' expr
lambda      = ( VAR | '(' [ VAR { ',' VAR } ] ')' ) '->' expr
command-call = COMMAND [ call ]                    (e.g. !print("x"), !len($a), !type($a))
```

## 7. Graphics

```
element     = '*' IDENT [ call ] { element-part } [ block ]
element-part = '@' position | prop | 'as' VAR | event
position    = '(' expr ',' expr ')' | IDENT { '-' IDENT }     (e.g. `center`, `top-left`)
prop        = '~' IDENT '(' [ arg { ',' arg } ] ')'
event       = '=>' IDENT [ '(' [ expr { ',' expr } ] ')' ] block
```

An `element` appears only at the start of a statement; `*` anywhere else in an
expression is multiplication. Inside an element block, children are `element` statements
and ordinary statements (`!live`, loops, conditions...).

`!window` takes `prop`s between its header and its block. `!part` instances are written
as elements: `*Counter(5)`.
