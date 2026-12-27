#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Uninstall m5606-lcd-ui and restore stock /usr/sbin/mmi_lcd.
# Usage: sh uninstall.sh [--purge]
set -e

PATH=/sbin:/bin:/usr/sbin:/usr/bin
export PATH

DEST=/mnt/data/m5606-lcd-ui
MGR="$DEST/m5606-lcd-ui.sh"
INIT_SCRIPT=/etc/init.d/m5606-lcd-ui
RC_LINK=/etc/rc5.d/S99zz-m5606-lcd-ui

if [ -x "$MGR" ]; then
  "$MGR" rollback
else
  if [ -L "$RC_LINK" ] || [ -f "$INIT_SCRIPT" ]; then
    mount -o remount,rw /
    rm -f "$RC_LINK" "$INIT_SCRIPT"
    sync
    mount -o remount,ro /
  fi
  ubus -t 3 call topapp.syslauchd daemon '{"name":"mmi_lcd","action":"start"}' >/dev/null 2>&1 || true
  echo "Restored stock /usr/sbin/mmi_lcd"
fi

if [ "$1" = "--purge" ]; then
  rm -rf "$DEST"
  echo "Purged $DEST"
fi
