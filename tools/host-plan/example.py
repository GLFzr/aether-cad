"""Restricted design rehearsal for nine pinned STEP files. No production or native CAD signoff."""
import argparse, hashlib, json, math, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SAMPLES = ROOT / 'docs/host-plan/samples'
def read(name):
    return json.loads((SAMPLES/name).read_text(encoding='utf-8-sig'))

def measure():
    """Re-measure only the internal calibration family. Knowingly assumes its frame and mm."""
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Cut
    from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox,BRepPrimAPI_MakeCylinder
    from OCP.gp import gp_Ax2,gp_Pnt,gp_Dir
    from OCP.STEPControl import STEPControl_Reader
    from OCP.BRepCheck import BRepCheck_Analyzer
    from OCP.BRepAdaptor import BRepAdaptor_Surface
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    from OCP.TopAbs import TopAbs_SOLID,TopAbs_FACE
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
    from OCP.GeomAbs import GeomAbs_Cylinder

    def parts(s,kind):
        it=TopExp_Explorer(s,kind)
        while it.More():
            yield it.Current()
            it.Next()

    def cut(a,b):
        op=BRepAlgoAPI_Cut(a,b)
        if not op.IsDone(): raise RuntimeError('cut failed')
        return op.Shape()

    def volume(s):
        p=GProp_GProps()
        BRepGProp.VolumeProperties_s(s,p)
        return abs(p.Mass())

    results={}
    for name,f in read('files.json').items():
        path=(ROOT/f['path']).resolve()
        if not path.is_relative_to(ROOT/'exports') or hashlib.sha256(path.read_bytes()).hexdigest()!=f['sha256']:
            raise ValueError('fixture mismatch '+name)
        reader=STEPControl_Reader()
        if int(reader.ReadFile(str(path)))!=1 or reader.TransferRoots()!=1: raise ValueError(name)
        shape=reader.OneShape()
        if len(list(parts(shape,TopAbs_SOLID)))!=1 or not BRepCheck_Analyzer(shape).IsValid():
            raise ValueError('invalid fixture '+name)
        axes=[]
        for face in parts(shape,TopAbs_FACE):
            a=BRepAdaptor_Surface(TopoDS.Face_s(face))
            if a.GetType()==GeomAbs_Cylinder:
                c=a.Cylinder()
                if abs(c.Axis().Direction().Z())<0.99999999: raise ValueError(name)
                p=c.Location()
                axes.append(tuple(round(v,7) for v in (p.X(),p.Y(),2*c.Radius())))
        holes=sorted(set(axes))
        info=dict(sha256=f['sha256'],cyl_faces=len(axes),axes=holes)
        results[name]=info
        if len(holes)!=5:
            info['scope']='unsupported'
            continue
        ref=BRepPrimAPI_MakeBox(150,90,14).Shape()
        for x,y,d in holes:
            cutter=BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(x,y,-1),gp_Dir(0,0,1)),d/2,16).Shape()
            ref=cut(ref,cutter)
        info.update(scope='plain_plate',residual_mm3=volume(cut(ref,shape))+volume(cut(shape,ref)))
    return results

def verdict(sample, index, old, new, delta, confirmed=True):
    # The simple plate has 4 small bores and exactly one large one. Constants are test-only.
    if confirmed is not True or delta not in (-6,0,6): return 'review','order_unconfirmed'
    values=[]
    for key in (old,new):
        rec=sample.get(key,{})
        if key not in index or index[key]['sha256']!=rec.get('sha256'): return 'review','evidence_mismatch'
        if rec.get('scope')!='plain_plate':return 'review','unsupported'
        residual=rec.get('residual_mm3')
        if type(residual) not in (int,float) or not math.isfinite(residual) or residual<0:
            return 'review','residual_unknown'
        axes=rec.get('axes',[])
        if len(axes)!=5 or any(len(h)!=3 or any(type(x) not in (int,float) or not math.isfinite(x)
                                                 for x in h) for h in axes):
            return 'review','axes_unknown'
        large=[h for h in axes if h[2]>30]
        if len(large)!=1:return 'review','axis_ambiguous'
        x,y,d=large[0]
        fixed=sorted(tuple(h) for h in axes if h[2]<=30)
        targets=[(15,15,11),(15,75,11),(135,15,11),(135,75,11)]
        err=max(abs(m-n) for h,t in zip(fixed,targets) for m,n in zip(h,t))
        values.append((x,max(err,abs(y-45),abs(d-42)),residual))
    x0=values[0][0]
    expected_base=81 if old.endswith('-C') else 75
    if abs(x0-expected_base)>0.001 or values[0][1]>0.001 or values[0][2]>0.01:
        return 'review','base_invalid'
    if values[1][1]>0.001 or values[1][2]>0.01:return 'block','invariant_changed'
    x1=values[1][0]
    if abs(x1-(expected_base+delta))>0.001:return 'block','hole_x_changed'
    return 'pass','checked_dimensions_only'

def run(sample):
    tests=read('cases.json')
    index=read('files.json')
    fails=[]
    for item in tests:
        actual,why=verdict(sample,index,*item['args'])
        print(item['id'],actual,why)
        if actual!=item['expected']:fails.append(item['id'])
    if fails:raise ValueError('unexpected results '+str(fails))
    print(len(tests),'cases matched | INTERNAL FIXTURES ONLY | native=review')
    
if __name__=='__main__':
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--measure',action='store_true',help='requires cadquery-ocp-novtk 7.9.3.1.1 and fixture STEPs')
    cli.add_argument('--save',type=Path,help='new observation file, no overwrite')
    args=cli.parse_args()
    if args.save and not args.measure:cli.error('--save requires --measure')
    samples=measure() if args.measure else read('observations.json')
    if args.save:
        with args.save.open('x',encoding='utf-8') as f:json.dump(samples,f,indent=2)
    run(samples)
