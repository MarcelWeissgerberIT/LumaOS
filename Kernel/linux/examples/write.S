// Linux AArch64. x0 ist der Deskriptor, x1 die Adresse und x2 die Länge.
// Auch bei Teilausgaben weiterarbeiten. Bei EINTR denselben Bereich wiederholen.
.text
.global write_all
.type write_all, %function
write_all:
    mov x9, x0
    cbz x2, .Ldone
.Lagain:
    mov x0, x9
    mov x8, #64
    svc #0
    cmn x0, #4
    b.eq .Lagain
    cmp x0, #0
    b.le .Lerror
    add x1, x1, x0
    subs x2, x2, x0
    b.ne .Lagain
.Ldone:
    mov x0, #0
    ret
.Lerror:
    mov x0, #4
    ret
.size write_all, .-write_all
.section .note.GNU-stack,"",%progbits
