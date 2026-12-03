#!/usr/bin/env bash
# R6: 178-test workspace baseline (T1 gate baseline). Main tree, warm target, -j 1.
set -u
export PATH="/c/Users/zsfzr/.cargo/bin:$PATH"
export TMP='G:\newcad\target\tmp'
export TEMP='G:\newcad\target\tmp'
LOG=/g/newcad/target/review/R6_workspace_test.log
PEAK=/g/newcad/target/review/R6_commit_peak.txt
cd /g/newcad || exit 1
echo "=== R6 workspace test baseline ===" > "$LOG"
date -u +"start_utc=%Y-%m-%dT%H:%M:%SZ" >> "$LOG"
echo "cmd: cargo test -j 1 --workspace (target=G:/newcad/target)" >> "$LOG"
: > "$PEAK"

powershell -NoProfile -Command "\$max=0; for(\$i=0; \$i -lt 900; \$i++){ \$o=Get-CimInstance Win32_OperatingSystem; \$c=(\$o.TotalVirtualMemorySize-\$o.FreeVirtualMemory)/1024/1024; if(\$c -gt \$max){ \$max=\$c; ('{0:F3} GB' -f \$max) | Out-File -FilePath 'G:/newcad/target/review/R6_commit_peak.txt' -Encoding ascii }; Start-Sleep -Seconds 5 }" >/dev/null 2>&1 &
SAMPLER=$!

T0=$(date +%s)
timeout 2400 cargo test -j 1 --workspace >> "$LOG" 2>&1
RC=$?
T1=$(date +%s)

date -u +"end_utc=%Y-%m-%dT%H:%M:%SZ" >> "$LOG"
echo "elapsed_s=$((T1-T0))" >> "$LOG"
echo "EXIT=$RC" >> "$LOG"
echo "--- summary lines ---" >> "$LOG"
grep -E "^test result:|Running .*target/debug/deps|^failures:" "$LOG" >> /g/newcad/target/review/R6_summary.txt 2>/dev/null || true
kill "$SAMPLER" 2>/dev/null
echo "R6_DONE rc=$RC elapsed=$((T1-T0))s"
