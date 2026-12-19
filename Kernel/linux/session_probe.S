// Normale ARM64-App auf demselben Laufwerk wie die angemeldete CLI.
// Nur Rückgabewerte prüfen. Keine gelesenen Gastdaten ausgeben.
.macro absent name, reason
    mov x19, #\reason
    mov x0, #-100
    adr x1, \name
    mov x2, #0
    mov x3, #0
    mov x8, #56
    svc #0
    cmn x0, #2
    b.ne finish
.endm
.text
.global _start
_start:
    absent identity, 11
    absent project, 12
    absent hosts, 13
    absent tty, 14

    mov x19, #15
    mov x0, #2
    mov x1, #1
    mov x2, #6
    mov x8, #198
    svc #0
    cmn x0, #13
    b.ne finish

    mov x19, #0
finish:
    mov x0, x19
    mov x8, #94
    svc #0

identity: .asciz "/home/luma/.codex/auth.json"
project:  .asciz "/project"
hosts:    .asciz "/etc/hosts"
tty:      .asciz "/dev/tty"
