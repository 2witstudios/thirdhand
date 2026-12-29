# Runs a command in a group of its own, for so many seconds at most. Then the whole group goes, and it ends with 124.
use POSIX ':sys_wait_h';
my $most = shift; my $pid = fork();
if (!$pid) { setpgrp(0, 0); exec @ARGV; exit 127 }
my $end = time + $most;
while (time < $end) { if (waitpid($pid, WNOHANG) == $pid) { exit($? & 127 ? 1 : $? >> 8) } select(undef, undef, undef, 0.2) }
print "OVER THE LIMIT of $most s\n"; system("ps -eo pid,pgid,time,args | awk '\$2 == $pid' | cut -c1-160");
kill 'KILL', -$pid; waitpid($pid, 0); exit 124;
