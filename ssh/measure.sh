#!/bin/bash
# Does a process that came over SSH see a Mach service of the person's desktop session? With a stand-in for thirdhand, and four sessions:
# the desktop (a job of gui/<uid>), this step of the runner, a login over SSH, and what that login left in the background.
set -uo pipefail
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "only on a hosted machine: it lets SSH in" >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd); w=$RUNNER_TEMP/ssh; mkdir -p "$w"
label=dev.purepoint.test.standin gui=gui/$(id -u) seen=$w/seen
clang -Wall -Wextra -Werror -fblocks "$here/seen.c" -framework Security -o "$seen" || exit 1
echo "RESULT macOS $(sw_vers -productVersion), at the desktop: $(stat -f %Su /dev/console | sed "s/^$(id -un)$/this user/")"
# The same keys as app/mac/bundle/agent.plist.
cat > "$w/standin.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>Label</key><string>$label</string>
<key>ProgramArguments</key><array><string>$seen</string><string>serve</string><string>$label.introduce</string></array>
<key>MachServices</key><dict><key>$label.introduce</key><true/></dict><key>LimitLoadToSessionType</key><string>Aqua</string>
<key>ProcessType</key><string>Interactive</string><key>ThrottleInterval</key><integer>1</integer></dict></plist>
P
# Only this machine's own key gets in, and the machine is thrown away.
mkdir -p ~/.ssh; chmod 700 ~/.ssh; ssh-keygen -q -t ed25519 -N '' -f "$w/key"; cat "$w/key.pub" >> ~/.ssh/authorized_keys; chmod 600 ~/.ssh/authorized_keys
sudo dseditgroup -o edit -a "$(id -un)" -t user com.apple.access_ssh 2>/dev/null
sudo launchctl enable system/com.openssh.sshd; sudo launchctl bootstrap system /System/Library/LaunchDaemons/ssh.plist 2>/dev/null
over() { ssh -i "$w/key" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o BatchMode=yes "$(id -un)@localhost" "$@"; }
for n in 1 2 3 4 5 6 7 8 9 10; do over true && break; sleep 2; done
over true || { echo "FAILED: SSH doesn't let us in"; exit 1; }
load() { launchctl bootout "$gui/$label" 2>/dev/null; sleep 1; if [ "$1" = loaded ]; then launchctl bootstrap "$gui" "$w/standin.plist" || echo "FAILED: not loaded"; fi; sleep 1; }
until_done() { for n in $(seq 90); do grep -q '^done ' "$1" 2>/dev/null && break; sleep 1; done; cat "$1"; grep -q '^done ' "$1" || echo "FAILED: $1 didn't end"; }
for state in loaded removed; do
  echo "== the job is $state"
  load $state
  cat > "$w/desk.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>Label</key><string>$label.desk</string><key>RunAtLoad</key><true/>
<key>ProgramArguments</key><array><string>/bin/bash</string><string>$here/one.sh</string><string>$seen</string><string>$label</string><string>desktop, $state</string></array>
<key>StandardOutPath</key><string>$w/desk-$state</string><key>StandardErrorPath</key><string>$w/desk-$state</string></dict></plist>
P
  launchctl bootstrap "$gui" "$w/desk.plist"; until_done "$w/desk-$state"; launchctl bootout "$gui/$label.desk" 2>/dev/null
  load $state; bash "$here/one.sh" "$seen" "$label" "the runner's step, $state"
  load $state; over /bin/bash "$here/one.sh" "$seen" "$label" "'over SSH, $state'"
  load $state; over "$seen" stay "$w/left-$state" "$w/go-$state" /bin/bash "$here/one.sh" "$seen" "$label" "'left by SSH, $state'"
  # The login has ended. What it left looks only now.
  sleep 3; echo "SSH logins now: $(pgrep -f 'sshd.*@notty' | wc -l | tr -d ' ')"; touch "$w/go-$state"; until_done "$w/left-$state"
done
launchctl bootout "$gui/$label" 2>/dev/null
echo "== done"
