#!/usr/bin/env bash
# W9 final verification battery (Lead)
set -uo pipefail
cd /g/newcad
export PATH="/c/Users/zsfzr/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/node/bin:$PATH"
OUT=docs/evidence/gui_waves/W9/verify_final
mkdir -p "$OUT"
NODE=node
port=9400

run_seq() { # plan slug port
  "$NODE" tools/ui_audit/cdp.mjs seq --port "$3" --plan "tools/ui_audit/plans/$1" --out "$OUT/$2" 2>&1 | tail -1 | sed "s/^/[$2] /"
}

echo "=== one-command plans ==="
for slug in model_hole model_fillet model_shell model_chamfer model_mirror model_surface; do
  port=$((port + 1))
  run_seq "verify_one_$slug.json" "one_$slug" "$port"
done

echo "=== interaction regressions ==="
port=$((port + 1)); run_seq "verify_focus_final.json" "focus" "$port"
port=$((port + 1)); run_seq "verify_params_final.json" "params" "$port"
port=$((port + 1)); run_seq "verify_palette_bool.json" "palette_bool" "$port"
port=$((port + 1)); run_seq "verify_422.json" "error422" "$port"
port=$((port + 1)); run_seq "verify_ctxmenu.json" "ctxmenu" "$port"
port=$((port + 1)); run_seq "verify_hud2.json" "hud" "$port"

echo "=== top bar real click audit (35 controls) ==="
port=$((port + 1))
"$NODE" tools/ui_audit/cdp.mjs click --port "$port" \
  --scope appbar,menubar,commandbar --each-reload --after-wait 700 \
  --out "$OUT/topbars_click" 2>&1 | tail -3

echo "=== scans at narrow widths ==="
for wh in "960 600" "1152 720" "1440 900"; do
  set -- $wh
  port=$((port + 1))
  "$NODE" tools/ui_audit/cdp.mjs scan --port "$port" --width "$1" --height "$2" \
    --scope appbar,menubar,commandbar --out "$OUT/scan_w$1" 2>&1 | tail -2
done

echo "=== done ==="
