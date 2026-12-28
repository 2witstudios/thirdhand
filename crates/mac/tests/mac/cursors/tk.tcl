# The same in Tk, which draws its fields itself.
wm title . Tk
wm geometry . 300x160+420+300
entry .password -show * -width 20
entry .text -width 20
.text insert 0 Words
pack .password .text
switch [lindex $argv 0] { password { focus -force .password } text { focus -force .text } default { focus -force . } }
update
set book [open [lindex $argv 1] w]
puts -nonewline $book [pid]
close $book
