#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Device-side installer for m5606-lcd-ui (run as root on M5606).
# Leaves /usr/sbin/mmi_lcd and /etc/syslaunchd.conf completely untouched.
set -e

PATH=/sbin:/bin:/usr/sbin:/usr/bin
export PATH

SRC_DIR=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
[ -f "$SRC_DIR/m5606-lcd-ui" ] || SRC_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)

DEST=/mnt/data/m5606-lcd-ui
BACKUP="$DEST/backup"
INIT_SCRIPT=/etc/init.d/m5606-lcd-ui
RC_LINK=/etc/rc5.d/S99zz-m5606-lcd-ui

ARCH=$(uname -m)
if [ "$ARCH" != "aarch64" ]; then
  echo "ERROR: expected aarch64, got $ARCH"
  exit 1
fi

if [ ! -e /dev/bsp_lcd ]; then
  echo "ERROR: /dev/bsp_lcd not found; aborting to keep stock UI intact."
  exit 1
fi

for f in m5606-lcd-ui m5606-lcd-ui.sh init.d-m5606-lcd-ui config.conf; do
  if [ ! -f "$SRC_DIR/$f" ]; then
    echo "ERROR: missing $SRC_DIR/$f"
    exit 1
  fi
done

mkdir -p "$BACKUP"

if [ -f /usr/sbin/mmi_lcd ] && [ ! -f "$BACKUP/mmi_lcd" ]; then
  cp -a /usr/sbin/mmi_lcd "$BACKUP/mmi_lcd"
fi
if [ -f /etc/syslaunchd.conf ] && [ ! -f "$BACKUP/syslaunchd.conf" ]; then
  cp -a /etc/syslaunchd.conf "$BACKUP/syslaunchd.conf"
fi

# Stop existing instance cleanly before replacing binary
if [ -x "$DEST/m5606-lcd-ui.sh" ]; then
  "$DEST/m5606-lcd-ui.sh" stop >/dev/null 2>&1 || true
fi

cp -f "$SRC_DIR/m5606-lcd-ui" "$DEST/m5606-lcd-ui.new"
chmod 755 "$DEST/m5606-lcd-ui.new"
mv -f "$DEST/m5606-lcd-ui.new" "$DEST/m5606-lcd-ui"

cp -f "$SRC_DIR/m5606-lcd-ui.sh" "$DEST/m5606-lcd-ui.sh"
cp -f "$SRC_DIR/init.d-m5606-lcd-ui" "$DEST/init.d-m5606-lcd-ui"
sed -i 's/\r$//' "$DEST/m5606-lcd-ui.sh" "$DEST/init.d-m5606-lcd-ui"
chmod 755 "$DEST/m5606-lcd-ui.sh" "$DEST/init.d-m5606-lcd-ui"

# Preserve existing user configuration on upgrades
if [ ! -f "$DEST/config.conf" ]; then
  cp -f "$SRC_DIR/config.conf" "$DEST/config.conf"
  sed -i 's/\r$//' "$DEST/config.conf"
  chmod 644 "$DEST/config.conf"
  echo "Installed default config to $DEST/config.conf"
else
  echo "Preserved existing $DEST/config.conf"
fi

# Install boot hook and disable stock mmi_lcd auto-start in /etc/syslaunchd.conf
# (original backed up in $BACKUP/syslaunchd.conf and restored on rollback).
remount_ro() {
  sync
  mount -o remount,ro / 2>/dev/null || true
}
trap remount_ro EXIT
mount -o remount,rw /
cp -f "$DEST/init.d-m5606-lcd-ui" "$INIT_SCRIPT"
chmod 755 "$INIT_SCRIPT"
ln -sf ../init.d/m5606-lcd-ui "$RC_LINK"

if [ -f /etc/syslaunchd.conf ] && grep -Eq '^name=mmi_lcd[[:space:]]*$' /etc/syslaunchd.conf; then
  awk '
    function flush_buf(    i, is_lcd) {
      is_lcd = 0
      for (i = 1; i <= n; i++) {
        if (buf[i] ~ /^name=mmi_lcd[[:space:]]*$/) { is_lcd = 1; break }
      }
      for (i = 1; i <= n; i++) {
        if (is_lcd && buf[i] != "" && buf[i] !~ /^#/) print "#" buf[i]
        else print buf[i]
      }
      n = 0
    }
    /^\[/ {
      if (n > 0) flush_buf()
      buf[++n] = $0
      next
    }
    /^[[:space:]]*$/ {
      if (n > 0) flush_buf()
      print $0
      next
    }
    {
      if (n > 0) buf[++n] = $0
      else print $0
    }
    END {
      if (n > 0) flush_buf()
    }
  ' /etc/syslaunchd.conf > /tmp/syslaunchd.conf.new
  if [ -s /tmp/syslaunchd.conf.new ]; then
    cp -f /tmp/syslaunchd.conf.new /etc/syslaunchd.conf
    chmod 644 /etc/syslaunchd.conf
  fi
  rm -f /tmp/syslaunchd.conf.new
fi

remount_ro
trap - EXIT

sha256sum \
  /usr/sbin/mmi_lcd \
  "$BACKUP/mmi_lcd" \
  /etc/syslaunchd.conf \
  "$BACKUP/syslaunchd.conf" \
  "$DEST/m5606-lcd-ui" \
  > "$BACKUP/SHA256SUMS.txt"

echo "=== Root mount ==="
grep ' / ' /proc/mounts
echo "=== Starting m5606-lcd-ui ==="
"$INIT_SCRIPT" restart
"$INIT_SCRIPT" status
echo "Done. Tip: run '$DEST/m5606-lcd-ui.sh test' first if testing on a different firmware build."
