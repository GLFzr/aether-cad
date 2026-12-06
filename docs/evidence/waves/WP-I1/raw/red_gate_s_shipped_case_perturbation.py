import json, os, sys
REPO = r'G:\newcad\.worktrees\WP-I1'
sys.path.insert(0, os.path.join(REPO, 'tools', 'gate_s'))
import driver
model = open(os.path.join(REPO, 'docs/evidence/deep_test/models/s02b_bracket_nochamfer.aether'), encoding='utf-8').read()
cases = json.load(open(os.path.join(REPO, 'tools/gate_s/cases/c_honesty.json'), encoding='utf-8'))
case = next(c for c in cases if c['id'] == 'C-AUDIT-M08-tnp')
inline = case['steps'][1]['source']
log_dir = os.path.join(REPO, 'target', 'gate_s_logs')
binary = r'C:\Users\zsfzr\AppData\Local\Temp\aether-app-master.exe'
server = driver.Server('default', binary, 18737, log_dir, 1.0)
server.start()
def sem(raw):
    j = json.loads(raw); snaps = j.get('snapshots') or []
    last = snaps[-1]
    out = {}
    for f in last.get('faces') or []:
        out[int(f['face_id'])] = (f.get('surface_kind'), None if f.get('normal') is None else [round(x,6) for x in f['normal']], bool(f.get('is_inner_cavity')))
    return out, last.get('volume_after_mm3')
try:
    r0 = server.evaluate(model); r1 = server.evaluate(inline)
    a, va = sem(r0['bytes']); b, vb = sem(r1['bytes'])
finally:
    server.stop()
shared = sorted(set(a) & set(b))
moved = [i for i in shared if a[i] != b[i]]
record = {
  "probe": "shipped C-AUDIT-M08-tnp perturbation (model L=200 vs inline L=220)",
  "source_of_case": "tools/gate_s/cases/c_honesty.json :: C-AUDIT-M08-tnp",
  "step1": "docs/evidence/deep_test/models/s02b_bracket_nochamfer.aether (param L = 200.0mm)",
  "step2": "inline source of the same case (param L = 220.0mm)",
  "id_lists_equal": sorted(a) == sorted(b),
  "before_face_ids": sorted(a), "after_face_ids": sorted(b),
  "volume_before_mm3": va, "volume_after_mm3": vb,
  "moved_semantic_face_ids": moved, "moved_count": len(moved), "shared_count": len(shared),
  "shipped_face_id_stable_assertion_ok": sorted(a) == sorted(b),
  "conclusion": "the shipped case DOES move a parameter (L 200 -> 220); its `face_id_stable` assertion compares only the id list, so it passes while %d of %d ids name a different face" % (len(moved), len(shared)),
}
out = os.path.join(REPO, 'docs/evidence/waves/WP-I1/raw/red_gate_s_shipped_case_perturbation.json')
json.dump(record, open(out, 'w', encoding='utf-8'), ensure_ascii=False, indent=2)
print(json.dumps({k: record[k] for k in ('id_lists_equal','volume_before_mm3','volume_after_mm3','moved_count','shared_count','shipped_face_id_stable_assertion_ok')}, ensure_ascii=False, indent=1))
print('moved ids:', moved)
