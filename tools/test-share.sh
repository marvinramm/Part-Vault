#!/bin/bash
# Two computers check in the same part at the same moment, on a Samba share opened the way GNOME
# Files does it (gvfs), mounted (cifs), or one each way (mixed). Runs in a throwaway container:
#
#   sudo podman run --rm --privileged --device /dev/fuse -v DIR:/w ubuntu:24.04 \
#     bash /w/test-share.sh gvfs|cifs|mixed [rounds]
#
# DIR holds this script, pv.zip (the plugin), plate.sc (part-vault/tests) and cli/solidcraft-cli.
set -u
MODE=$1 ROUNDS=${2:-50}
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq >/dev/null && apt-get install -y -qq samba cifs-utils gvfs-backends gvfs-fuse gvfs-daemons libglib2.0-bin dbus fuse3 jq unzip >/dev/null 2>&1
useradd -m cad; mkdir -p /cad; chown cad /cad
printf '[global]\nserver min protocol = SMB2\n[cad]\npath = /cad\nread only = no\nvalid users = cad\nforce user = cad\n' >/etc/samba/smb.conf
printf 'test\ntest\n' | smbpasswd -a -s cad >/dev/null
smbd -D; sleep 1

cat >/computer.sh <<'E'
n=$1 how=$2 rounds=$3
mkdir -p "$SOLIDCRAFT_SETTINGS_DIR" /h$n/plugins
if [ "$how" = gvfs ]; then
  mkdir -p $XDG_RUNTIME_DIR/gvfs
  /usr/libexec/gvfsd >/dev/null 2>&1 & sleep 1
  /usr/libexec/gvfsd-fuse $XDG_RUNTIME_DIR/gvfs -f >/dev/null 2>&1 & sleep 1
  printf 'cad\nWORKGROUP\ntest\n' | gio mount smb://127.0.0.1/cad >/dev/null 2>&1; sleep 1
  share=$(ls -d $XDG_RUNTIME_DIR/gvfs/*)
else
  share=/mnt$n; mkdir -p $share
  mount -t cifs //127.0.0.1/cad $share -o username=cad,password=test,vers=3.1.1,nosharesock
fi
echo "computer $n: $share"
cli="/w/cli/solidcraft-cli --keep-plugin-approvals --plugins-dir /h$n/plugins"
approval=$($cli exec plugin.install "$(jq -n --arg p "$share" '{path: "/w/pv.zip", approve: {command_groups: ["file", "doc"], folders: [{name: "workspace", path: $p, read: true, write: true}]}}')" 2>/dev/null | jq -r .approval)
run() { # entry, parameters, design, save?
  $cli exec --in "$share/$3" ${4:+--save "$share/$3"} plugin.run "$(jq -n --arg p /h$n/plugins/part-vault --arg a "$approval" --arg e "$1" --argjson q "$2" '{path: $p, approval: $a, entry: $e, params: $q}')" 2>/tmp/err$n | jq -c '.result | {version, label, parts, restored} | with_entries(select(.value != null))'
  grep -a '^error' /tmp/err$n
}
meet() { touch /$1.$n; while [ ! -e /$1.1 ] || [ ! -e /$1.2 ]; do sleep .02; done; }
if [ $n = 1 ]; then
  mkdir -p $share/Case; cp /w/plate.sc $share/Case/Lid.sc; cp /w/plate.sc $share/Case/same.sc
  echo "check in:"; run check-in '{"comment": "one"}' Case/Lid.sc save; run check-in '{"comment": "two"}' Case/Lid.sc save
  echo "restore:"; run restore '{"row": "v1"}' Case/Lid.sc
  echo "after moving the file:"; mv $share/Case/Lid.sc $share/Lid.sc; run check-in '{"anyway": true}' Lid.sc save; run refresh '{}' Lid.sc
fi
[ $n = 1 ] || while [ ! -e /first ]; do sleep .2; done
echo "registered: $(run settings "{\"computer\": \"$n\"}" Case/same.sc)"
touch /first
meet ready
for i in $(seq $rounds); do
  meet round$i
  run check-in "{\"comment\": \"$n-$i\", \"anyway\": true}" Case/same.sc >>/race$n
done
meet done
E
for n in 1 2; do
  how=$MODE; [ "$MODE" = mixed ] && { [ $n = 1 ] && how=gvfs || how=cifs; }
  mkdir -p /run/u$n /h$n
  HOME=/h$n XDG_RUNTIME_DIR=/run/u$n SOLIDCRAFT_SETTINGS_DIR=/h$n/settings dbus-run-session -- bash /computer.sh $n $how $ROUNDS >/out$n 2>/dev/null &
done
wait
cat /out1 /out2
versions=/cad/Case/versions bad=0
for n in 1 2; do
  echo "computer $n: $(grep -c '"version"' /race$n) of $ROUNDS checked in, refused:"
  grep -a '^error' /race$n | sed -E 's/v[0-9]+/vN/g; s/^error: Part Vault[^:]*: //' | cut -c1-110 | sort | uniq -c
done
while read -r n comment; do
  unzip -p "$(printf '%s/same_v%03d.sc' $versions "$n")" plugins/part-vault/data.json | grep -q "\"$comment\"" || bad=$((bad + 1))
done < <(jq -r '.versions[] | "\(.n) \(.comment)"' $versions/same.json)
won=$(cat /race1 /race2 | grep -c '"version"') twice=$(cat /race1 /race2 | grep -oE '"version":[0-9]+' | sort | uniq -d | wc -l)
files=$(ls $versions/same_v*.sc | wc -l) listed=$(jq '.versions | length' $versions/same.json)
echo "$MODE: $won checked in, $files files, $listed listed, $twice numbers given twice, $bad files with another version in them"
[ "$won" = "$files" ] && [ "$won" = "$listed" ] && [ "$twice" = 0 ] && [ "$bad" = 0 ] && echo PASSED || { echo FAILED; exit 1; }
