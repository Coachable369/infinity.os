/* Image-only AAPCS64 floating-point to kernel soft-float compiler-intrinsic boundary. */
.text
.align 2
.global __extenddftf2
.type __extenddftf2, %function
// ------------------------=
// FUNC: __extenddftf2
// DESC: Converts native C double in d0 through the existing soft-float primitive and returns binary128 in q0.
// ------------------=
__extenddftf2:
    stp x29, x30, [sp, #-16]!
    mov x29, sp
    fmov x0, d0
    bl image_soft_extenddftf2
    fmov d0, x0
    mov v0.d[1], x1
    ldp x29, x30, [sp], #16
    ret
.size __extenddftf2, .-__extenddftf2

.align 2
.global __trunctfdf2
.type __trunctfdf2, %function
// ------------------------=
// FUNC: __trunctfdf2
// DESC: Passes native C binary128 in q0 to the existing soft-float primitive and returns its rounded double in d0.
// ------------------=
__trunctfdf2:
    stp x29, x30, [sp, #-16]!
    mov x29, sp
    fmov x0, d0
    mov x1, v0.d[1]
    bl image_soft_trunctfdf2
    fmov d0, x0
    ldp x29, x30, [sp], #16
    ret
.size __trunctfdf2, .-__trunctfdf2
.section .note.GNU-stack,"",%progbits
