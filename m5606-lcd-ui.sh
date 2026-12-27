#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# M5606 Rust LCD UI manager (/mnt/data/m5606-lcd-ui/m5606-lcd-ui.sh)
# Preserves original /usr/sbin/mmi_lcd untouched and keeps a backup of
# /etc/syslaunchd.conf at /mnt/data/m5606-lcd-ui/backup/syslaunchd.conf.
# Provides zero-polling supervision, backlight GPIO init, circuit-breaker
# fallback, cold-boot guard, and one-click rollback.
PATH=/sbin:/bin:/usr/sbin:/usr/bin
export PATH

DIR=/mnt/data/m5606-lcd-ui
BIN="$DIR/m5606-lcd-ui"
CFG="$DIR/config.conf"
BACKUP="$DIR/backup"
SUP_PIDFILE=/var/run/m5606-lcd-ui-sup.pid
PIDFILE=/var/run/m5606-lcd-ui.pid
LOCKFILE=/var/run/m5606-lcd-ui.lock
LOGFILE=/tmp/m5606-lcd-ui.log
INIT_SCRIPT=/etc/init.d/m5606-lcd-ui
RC_LINK=/etc/rc5.d/S99zz-m5606-lcd-ui
SYSLAUNCHD_CONF=/etc/syslaunchd.conf
MAX_LOG_BYTES=32768

pid_alive() {
  f="$1"
  [ -s "$f" ] || return 1
  p=$(cat "$f" 2>/dev/null)
  case "$p" in ''|*[!0-9]*) return 1 ;; esac
  kill -0 "$p" 2>/dev/null
}

sup_running() {
  pid_alive "$SUP_PIDFILE"
}

is_running() {
  pid_alive "$PIDFILE"
}

get_uptime_sec() {
  awk '{printf "%d",$1}' /proc/uptime 2>/dev/null || echo 999
}

syslaunchd_mmi_lcd_enabled() {
  [ -f "$SYSLAUNCHD_CONF" ] && grep -Eq '^name=mmi_lcd[[:space:]]*$' "$SYSLAUNCHD_CONF"
}

ensure_backlight_gpio() {
  bl_path="/sys/class/gpio/gpio222/value"
  if [ -r "$CFG" ]; then
    cfg_bl=$(awk -F= '/^[[:space:]]*backlight_gpio[[:space:]]*=/{sub(/^[^=]*=/,""); gsub(/^[[:space:]]+|[[:space:]]+$/,""); print; exit}' "$CFG" 2>/dev/null)
    [ -n "$cfg_bl" ] && bl_path="$cfg_bl"
  fi

  bl_num=$(printf '%s' "$bl_path" | sed -n 's|.*/gpio\([0-9][0-9]*\)/value$|\1|p')
  case "$bl_num" in
    ''|*[!0-9]*) return 0 ;;
  esac

  gpio_dir="/sys/class/gpio/gpio${bl_num}"
  if [ ! -e "${gpio_dir}/value" ] && [ -w /sys/class/gpio/export ]; then
    echo "$bl_num" > /sys/class/gpio/export 2>/dev/null || true
    # Brief wait for sysfs node creation
    i=0
    while [ "$i" -lt 5 ] && [ ! -e "${gpio_dir}/value" ]; do
      sleep 1
      i=$((i + 1))
    done
  fi
  if [ -w "${gpio_dir}/direction" ]; then
    echo out > "${gpio_dir}/direction" 2>/dev/null || true
  fi
}

rotate_log() {
  if [ -f "$LOGFILE" ]; then
    sz=$(wc -c < "$LOGFILE" 2>/dev/null || echo 0)
    case "$sz" in ''|*[!0-9]*) sz=0 ;; esac
    if [ "$sz" -gt "$MAX_LOG_BYTES" ]; then
      : > "$LOGFILE"
    fi
  fi
}

stop_stock_lcd() {
  # Fast path: if mmi_lcd is already disabled in syslaunchd.conf and not running, return immediately
  if ! pidof mmi_lcd >/dev/null 2>&1 && ! syslaunchd_mmi_lcd_enabled; then
    return 0
  fi

  UP=$(get_uptime_sec)

  # Wait up to 10s for topapp.syslauchd to appear on ubus
  i=0
  while [ "$i" -lt 10 ]; do
    if ubus list 2>/dev/null | grep -Fq 'topapp.syslauchd'; then
      break
    fi
    sleep 1
    i=$((i + 1))
  done

  # On cold boot with mmi_lcd still enabled in syslaunchd.conf, wait briefly for it to appear
  if [ "$UP" -lt 90 ] && syslaunchd_mmi_lcd_enabled && ! pidof mmi_lcd >/dev/null 2>&1; then
    i=0
    while [ "$i" -lt 15 ]; do
      if pidof mmi_lcd >/dev/null 2>&1; then
        break
      fi
      sleep 1
      i=$((i + 1))
    done
  fi

  if pidof mmi_lcd >/dev/null 2>&1; then
    ubus -t 3 call topapp.syslauchd daemon '{"name":"mmi_lcd","action":"stop"}' >/dev/null 2>&1 || true
    i=0
    while [ "$i" -lt 2 ]; do
      pidof mmi_lcd >/dev/null 2>&1 || return 0
      sleep 1
      i=$((i + 1))
    done
    if pidof mmi_lcd >/dev/null 2>&1; then
      killall mmi_lcd 2>/dev/null || true
      sleep 1
    fi
  fi
}

start_stock_lcd() {
  ubus -t 3 call topapp.syslauchd daemon '{"name":"mmi_lcd","action":"start"}' >/dev/null 2>&1 || true
  sleep 1
  if ! pidof mmi_lcd >/dev/null 2>&1 && [ -x /usr/sbin/mmi_lcd ]; then
    /usr/sbin/mmi_lcd </dev/null >/dev/null 2>&1 &
  fi
}

stop_ui() {
  # Stop supervisor first so it does not respawn the child
  if sup_running; then
    sp=$(cat "$SUP_PIDFILE" 2>/dev/null)
    kill -TERM "$sp" 2>/dev/null || true
    i=0
    while [ "$i" -lt 5 ]; do
      kill -0 "$sp" 2>/dev/null || break
      sleep 1
      i=$((i + 1))
    done
    kill -KILL "$sp" 2>/dev/null || true
  fi

  if is_running; then
    cp=$(cat "$PIDFILE" 2>/dev/null)
    kill -TERM "$cp" 2>/dev/null || true
    sleep 1
    kill -KILL "$cp" 2>/dev/null || true
  fi

  if pidof m5606-lcd-ui >/dev/null 2>&1; then
    killall m5606-lcd-ui 2>/dev/null || true
  fi

  rm -f "$PIDFILE" "$SUP_PIDFILE"
}

run_supervisor() {
  exec 9>"$LOCKFILE"
  flock -n 9 || exit 0
  echo $$ > "$SUP_PIDFILE"

  STOPPING=0
  CHILD=""
  GUARD_PID=""

  cleanup() {
    STOPPING=1
    if [ -n "$GUARD_PID" ] && kill -0 "$GUARD_PID" 2>/dev/null; then
      kill -TERM "$GUARD_PID" 2>/dev/null || true
      wait "$GUARD_PID" 2>/dev/null || true
    fi
    GUARD_PID=""
    if [ -n "$CHILD" ] && kill -0 "$CHILD" 2>/dev/null; then
      kill -TERM "$CHILD" 2>/dev/null || true
      wait "$CHILD" 2>/dev/null || true
    fi
    rm -f "$PIDFILE" "$SUP_PIDFILE"
    exit 0
  }
  trap cleanup TERM INT

  ensure_backlight_gpio
  UP=$(get_uptime_sec)
  stop_stock_lcd

  # Cold-boot defense-in-depth guard: check every 5s until uptime >= 120s
  if [ "$UP" -lt 120 ]; then
    SUP_SELF=$$
    (
      while :; do
        sleep 5
        [ -r "$SUP_PIDFILE" ] || exit 0
        [ "$(cat "$SUP_PIDFILE" 2>/dev/null)" = "$SUP_SELF" ] || exit 0
        if pidof mmi_lcd >/dev/null 2>&1; then
          ubus -t 3 call topapp.syslauchd daemon '{"name":"mmi_lcd","action":"stop"}' >/dev/null 2>&1 || true
          killall mmi_lcd 2>/dev/null || true
        fi
        NOW_UP=$(get_uptime_sec)
        [ "$NOW_UP" -ge 120 ] && exit 0
      done
    ) 9>&- </dev/null >/dev/null 2>&1 &
    GUARD_PID=$!
  fi

  FAILS=0
  WINDOW_START=$(date +%s 2>/dev/null || echo 0)

  while :; do
    rotate_log
    ensure_backlight_gpio
    "$BIN" --config "$CFG" 9>&- </dev/null >>"$LOGFILE" 2>&1 &
    CHILD=$!
    echo "$CHILD" > "$PIDFILE"
    wait "$CHILD"
    RC=$?
    CHILD=""

    [ "$STOPPING" = 1 ] && cleanup

    NOW=$(date +%s 2>/dev/null || echo 0)
    DIFF=$((NOW - WINDOW_START))
    if [ "$DIFF" -gt 60 ] || [ "$DIFF" -lt 0 ]; then
      FAILS=1
      WINDOW_START=$NOW
    else
      FAILS=$((FAILS + 1))
    fi

    if [ "$FAILS" -ge 5 ]; then
      MSG="m5606-lcd-ui crashed $FAILS times in ${DIFF}s (last rc=$RC); circuit breaker triggered, falling back to stock mmi_lcd"
      echo "$(date '+%Y-%m-%d %H:%M:%S' 2>/dev/null) $MSG" >> "$LOGFILE"
      logger -t m5606-lcd-ui "$MSG" 2>/dev/null || true
      if [ -n "$GUARD_PID" ] && kill -0 "$GUARD_PID" 2>/dev/null; then
        kill -TERM "$GUARD_PID" 2>/dev/null || true
        wait "$GUARD_PID" 2>/dev/null || true
      fi
      GUARD_PID=""
      rm -f "$PIDFILE" "$SUP_PIDFILE"
      start_stock_lcd
      exit 1
    fi

    sleep 2
  done
}

start_ui() {
  [ -x "$BIN" ] || { echo "ERROR: $BIN not executable"; exit 1; }
  if sup_running && is_running; then
    echo "m5606-lcd-ui already running (sup=$(cat "$SUP_PIDFILE"), pid=$(cat "$PIDFILE"))"
    return 0
  fi

  stop_ui
  "$DIR/m5606-lcd-ui.sh" supervisor </dev/null >/dev/null 2>&1 &

  # Wait up to 8s for supervisor + binary to report alive.
  # Never kill supervisor or roll back from start_ui(); the 5-crash circuit breaker owns fallback.
  i=0
  while [ "$i" -lt 8 ]; do
    sleep 1
    if sup_running && is_running; then
      echo "m5606-lcd-ui started (sup=$(cat "$SUP_PIDFILE"), pid=$(cat "$PIDFILE"))"
      return 0
    fi
    i=$((i + 1))
  done

  if sup_running; then
    echo "m5606-lcd-ui supervisor running (sup=$(cat "$SUP_PIDFILE")); waiting for UI child"
    return 0
  fi

  echo "ERROR: m5606-lcd-ui supervisor exited unexpectedly"
  exit 1
}

remount_ro() {
  sync
  mount -o remount,ro / 2>/dev/null || true
}

case "$1" in
  start)
    start_ui
    ;;
  stop)
    stop_ui
    echo "m5606-lcd-ui stopped"
    ;;
  restart)
    stop_ui
    start_ui
    ;;
  supervisor)
    run_supervisor
    ;;
  test)
    [ -x "$BIN" ] || { echo "ERROR: $BIN not executable"; exit 1; }
    stop_ui
    ensure_backlight_gpio
    stop_stock_lcd
    "$BIN" --config "$CFG" --test-pattern
    ;;
  rollback)
    stop_ui
    if [ -L "$RC_LINK" ] || [ -f "$INIT_SCRIPT" ] || [ -f "$BACKUP/syslaunchd.conf" ]; then
      trap remount_ro EXIT
      mount -o remount,rw / 2>/dev/null || true
      if [ -f "$BACKUP/syslaunchd.conf" ]; then
        cp -f "$BACKUP/syslaunchd.conf" "$SYSLAUNCHD_CONF"
        chmod 644 "$SYSLAUNCHD_CONF"
      fi
      rm -f "$RC_LINK" "$INIT_SCRIPT"
      remount_ro
      trap - EXIT
    fi
    start_stock_lcd
    echo "Rolled back to stock /usr/sbin/mmi_lcd"
    ;;
  status)
    if sup_running; then
      echo "lcd_supervisor=running pid=$(cat "$SUP_PIDFILE")"
    else
      echo "lcd_supervisor=stopped"
    fi
    if is_running; then
      p=$(cat "$PIDFILE")
      echo "m5606-lcd-ui=running pid=$p"
      grep -E 'VmRSS|Threads' "/proc/$p/status" 2>/dev/null || true
    else
      echo "m5606-lcd-ui=stopped"
    fi
    if pidof mmi_lcd >/dev/null 2>&1; then
      echo "stock_mmi_lcd=running pid=$(pidof mmi_lcd)"
    else
      echo "stock_mmi_lcd=stopped"
    fi
    if [ -L "$RC_LINK" ] || [ -e "$RC_LINK" ]; then
      echo "boot_autostart=enabled"
    else
      echo "boot_autostart=disabled"
    fi
    if syslaunchd_mmi_lcd_enabled; then
      echo "syslaunchd_mmi_lcd=enabled"
    else
      echo "syslaunchd_mmi_lcd=disabled"
    fi
    ;;
  *)
    echo "Usage: $0 {start|stop|restart|supervisor|test|rollback|status}"
    exit 1
    ;;
esac
