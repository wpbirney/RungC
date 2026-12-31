if exists('b:current_syntax')
    finish
endif
syntax case match
syntax keyword rungcKeyword target const macro init scan when master skip_if return if else for switch case break continue default
syntax keyword rungcType void bit word int dword long float
syntax match rungcCall /\<[a-zA-Z_][a-zA-Z_0-9]*\ze\s*(/
syntax match rungcAddress /\c\<\%([IQMDRTC]\|TC\|TP\|CC\|CP\)\d\+\%(\.\d\+\)\?\>/
syntax match rungcNumber /\<\%(0[xX][0-9a-fA-F]\+\|\d\+\%(\.\d\+\)\?\)\>/
syntax region rungcString start=/"/ end=/"/ oneline
syntax match rungcComment +//.*+
syntax region rungcComment start=+/\*+ end=+\*/+
highlight default link rungcKeyword Keyword
highlight default link rungcType Type
highlight default link rungcCall Function
highlight default link rungcAddress Constant
highlight default link rungcNumber Number
highlight default link rungcString String
highlight default link rungcComment Comment
let b:current_syntax = 'rungc'
