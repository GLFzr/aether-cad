import glob, os, json, re

rows = []
for f in glob.glob('tmp/exports/*/parts/*.stp'):
    s = open(f, encoding='utf-8', errors='replace').read()
    parts = f.replace('\\', '/').split('/')
    g = parts[2]
    rows.append(dict(
        name=os.path.basename(f)[:-4], grp=g, bytes=len(s),
        manifold=s.count('MANIFOLD_SOLID_BREP'), faceted=s.count('FACETED_BREP'),
        cyl=s.count('CYLINDRICAL_SURFACE'), cone=s.count('CONICAL_SURFACE'),
        sphere=s.count('SPHERICAL_SURFACE'), torus=s.count('TOROIDAL_SURFACE'),
        bsplinesurf=s.count('B_SPLINE_SURFACE('), plane=s.count('PLANE('),
        pcurve=s.count('PCURVE'), circle=s.count('CIRCLE('), poly=s.count('POLY_LOOP'),
        advface=s.count('ADVANCED_FACE'), bsplinecurve=s.count('B_SPLINE_CURVE')))
json.dump(rows, open('tmp/step_inventory.json', 'w'), indent=1)

print('parts', len(rows))
for g in ['chassis', 'turbofan', 'porsche911']:
    gr = [r for r in rows if r['grp'] == g]
    fa = [r for r in gr if r['faceted'] > 0]
    print(f"{g}: parts={len(gr)} exact={len(gr)-len(fa)} faceted={len(fa)} "
          f"cylFaces={sum(r['cyl'] for r in gr)} bsplineSurf={sum(r['bsplinesurf'] for r in gr)} "
          f"pcurve={sum(r['pcurve'] for r in gr)} MB={sum(r['bytes'] for r in gr)/1e6:.2f}")
    print('   faceted:', [(r['name'], r['poly']) for r in fa])

fa = [r for r in rows if r['faceted'] > 0]
ex = [r for r in rows if r['faceted'] == 0]
curved = [r for r in ex if r['cyl'] + r['cone'] + r['sphere'] + r['torus'] + r['bsplinesurf'] > 0]
print(f"\nTOTAL exact={len(ex)} faceted={len(fa)}")
print(f"exact with analytic curved surface={len(curved)}")
print("exact with NO curved analytic surface:", [(r['name'], r['plane'], r['cyl'], r['bsplinesurf']) for r in ex if r not in curved])

print("\nper-part surface census (top 12 by face count):")
for r in sorted(rows, key=lambda r: -r['advface'])[:12]:
    print(f"  {r['name'][:40]:40s} adv={r['advface']:5d} plane={r['plane']:5d} cyl={r['cyl']:4d} "
          f"bspl={r['bsplinesurf']:3d} circ={r['circle']:5d} poly={r['poly']:5d} bytes={r['bytes']}")

print("\nunified assemblies:")
for g in ['chassis', 'turbofan', 'porsche911']:
    f = glob.glob(f'tmp/exports/{g}/*Unified*Assembly.stp')
    if f:
        s = open(f[0], encoding='utf-8', errors='replace').read()
        print(f"  {g}: MB={len(s)/1e6:.2f} NAUO={s.count('NEXT_ASSEMBLY_USAGE_OCCURRENCE')} "
              f"MANIFOLD={s.count('MANIFOLD_SOLID_BREP')} FACETED={s.count('FACETED_BREP')} "
              f"MAPPED_ITEM={s.count('MAPPED_ITEM')} AP242={'AP242' in s}")

print("\nmanifest keys:", list(json.load(open('tmp/exports/chassis/chassis_assembly_manifest.json')).keys())[:12])
