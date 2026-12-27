#!/usr/bin/env bash
set -euo pipefail

# Helper script to capture a real live screenshot of Back Pain't on Linux.
# Does NOT overwrite assets/preview.png unless passed explicitly as the output path.
#
# Usage:
#   ./scripts/capture-preview.sh [binary_path] [output_png]
#
# Example:
#   ./scripts/capture-preview.sh ./target/release/BackPaint ./preview-live.png

BIN="${1:-./target/release/BackPaint}"
OUT="${2:-./preview-live.png}"
WAIT_SECS="${WAIT_SECS:-4}"
GEOM="${GEOM:-1280x800x24}"

if [ ! -x "${BIN}" ]; then
  echo "Error: binary not found or not executable: ${BIN}" >&2
  echo "Build it first with: cargo build --release --bin BackPaint" >&2
  exit 1
fi

pick_capture_tool() {
  for tool in import scrot maim xwd; do
    if command -v "${tool}" >/dev/null 2>&1; then
      echo "${tool}"
      return 0
    fi
  done
  return 1
}

CAPTURE_TOOL="$(pick_capture_tool || true)"
if [ -z "${CAPTURE_TOOL}" ]; then
  echo "Error: no screenshot utility found (need one of: import [imagemagick], scrot, maim, xwd)." >&2
  echo "Install on Debian/Ubuntu: sudo apt-get install -y imagemagick" >&2
  exit 1
fi

capture_display() {
  local display_num="$1"
  local app_pid=""
  cleanup() {
    if [ -n "${app_pid}" ] && kill -0 "${app_pid}" 2>/dev/null; then
      kill "${app_pid}" 2>/dev/null || true
      wait "${app_pid}" 2>/dev/null || true
    fi
  }
  trap cleanup EXIT

  DISPLAY="${display_num}" "${BIN}" &
  app_pid=$!
  sleep "${WAIT_SECS}"

  case "${CAPTURE_TOOL}" in
    import)
      DISPLAY="${display_num}" import -window root "${OUT}"
      ;;
    scrot)
      DISPLAY="${display_num}" scrot "${OUT}"
      ;;
    maim)
      DISPLAY="${display_num}" maim "${OUT}"
      ;;
    xwd)
      local tmp_xwd="${OUT}.xwd"
      DISPLAY="${display_num}" xwd -root -out "${tmp_xwd}"
      if command -v convert >/dev/null 2>&1; then
        convert "${tmp_xwd}" "${OUT}"
        rm -f "${tmp_xwd}"
      else
        echo "Saved raw XWD to ${tmp_xwd} (install imagemagick to convert to PNG)." >&2
        exit 1
      fi
      ;;
  esac
  echo "Captured screenshot to ${OUT}"
}

if [ -n "${DISPLAY:-}" ] && [ "${USE_XVFB:-0}" != "1" ]; then
  capture_display "${DISPLAY}"
elif command -v xvfb-run >/dev/null 2>&1; then
  xvfb-run -a -s "-screen 0 ${GEOM}" bash -c '
    set -euo pipefail
    bin="$1"
    out="$2"
    wait_secs="$3"
    tool="$4"
    "${bin}" &
    app_pid=$!
    trap "kill ${app_pid} 2>/dev/null || true; wait ${app_pid} 2>/dev/null || true" EXIT
    sleep "${wait_secs}"
    case "${tool}" in
      import) import -window root "${out}" ;;
      scrot)  scrot "${out}" ;;
      maim)   maim "${out}" ;;
      xwd)
        tmp_xwd="${out}.xwd"
        xwd -root -out "${tmp_xwd}"
        if command -v convert >/dev/null 2>&1; then
          convert "${tmp_xwd}" "${out}"
          rm -f "${tmp_xwd}"
        else
          echo "Saved raw XWD to ${tmp_xwd} (install imagemagick to convert to PNG)." >&2
          exit 1
        fi
        ;;
    esac
  ' _ "${BIN}" "${OUT}" "${WAIT_SECS}" "${CAPTURE_TOOL}"
  echo "Captured screenshot to ${OUT}"
else
  echo "Error: no DISPLAY set and xvfb-run is not installed." >&2
  exit 1
fi
