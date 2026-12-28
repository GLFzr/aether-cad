"""Read-only queue for host-plan TASKS.md. The lead owns the local status file."""
import argparse
from dataclasses import dataclass
import json
from pathlib import Path
import re

ROOT=Path(__file__).resolve().parents[2]
DOC=ROOT/'docs/host-plan'
STATE=ROOT/'docs/evidence/host-plan/state.json'

@dataclass(frozen=True)
class Card:
    key:str
    name:str
    needs:tuple
    scope:str
    resource:str
    deliver:str
    test:str

    @property
    def stage(self):return int(self.key[1])

def ensure(test,why):
    if not test:raise ValueError(why)

def cards(source=None):
    out={}
    if source is None:source=(DOC/'TASKS.md').read_text(encoding='utf-8-sig')
    for line in source.splitlines():
        if not re.match(r'^\|\s*R\d',line):continue
        cols=[c.strip() for c in line.strip('|').split('|')]
        ensure(len(cols)==7 and all(cols),line)
        k,title,needs,path,resource,deliver,test=cols
        deps=tuple(needs.split()) if needs!='-' else ()
        ensure(k not in out and all(d in out for d in deps),k+' 重复或依赖未定义')
        ensure(resource in ('desk','field','light','bench'),k+' 资源未知')
        ensure(re.fullmatch(r'(?:apps|tools|tests|contracts|docs)/(?:[\w.-]+/)+',path)
               and all(s not in ('.','..') for s in path.split('/')),k+' 路径异常')
        for t in out.values():
            a,b=path.lower(),t.scope.lower()
            ensure(not (a.startswith(b) or b.startswith(a)),k+' 路径冲突 '+t.key)
        out[k]=Card(k,title,deps,path,resource,deliver,test)
    ensure(list(out)==[f'R{s}{n}' for s in range(5) for n in range(1,10)],'任务缺失或排序异常')
    return out

def nonempty(r,*keys):
    return all(isinstance(r.get(k),str) and r[k].strip() for k in keys)

def queue(items,state,slots):
    ensure(1<=slots<=99,'席位总数须为正数，不含总控')
    records=state['tasks']
    gates=state['decisions']
    ensure(set(records)<=set(items) and set(gates)<={f'R{i}' for i in range(5)},'未知任务或阶段')
    stage=0
    paused=None
    done=set()
    users=set()
    active=[]
    submitted=[]
    lock=False
    for key,t in items.items():
        if key not in records:continue
        r=records[key]; status=r['status']
        ensure(status in ('running','submitted','reviewing','accepted','blocked'), key+' 状态不支持')
        ensure(set(t.needs)<=done,key+' 前置未签收')
        ensure(nonempty(r,'author','tree','base') and re.fullmatch('[0-9a-f]{40}',r['base']),key+' 缺作者、工作树或基线')
        if status=='blocked':ensure(nonempty(r,'note'),key+' 缺中断断点')
        if status in ('submitted','reviewing','accepted'):
            ensure(re.fullmatch('[0-9a-f]{40}',r['sha']) and r['sha']!=r['base'],key+' 缺有效工作提交')
        if status in ('reviewing','accepted'):
            ensure(nonempty(r,'reviewer') and r['reviewer'].strip()!=r['author'].strip(),key+' 禁止自审')
        if status=='accepted':
            ensure(nonempty(r,'proof') and r.get('reviewed_sha')==r['sha'],key+' 证据缺失或错版')
            done.add(key)
        if status=='submitted':submitted.append(key)
        if status in ('running','reviewing'):
            user=r['author' if status=='running' else 'reviewer'].strip()
            ensure(user not in users,user+' 已在岗')
            users.add(user); active.append(key)
            if t.resource in ('desk','bench'):
                ensure(not lock,'机器窗口冲突 '+key)
                lock=True
    for sid,g in sorted(gates.items()):
        ensure(not paused and sid=='R'+str(stage),'阶段决定有跳跃或越过暂停')
        v=g['decision']
        ensure(v in ('continue','hold','stop','finish') and nonempty(g,'owner','proof'),sid+' 缺决定记录')
        if v in ('continue','finish'):
            ensure(all(key in done for key,t in items.items() if t.stage==stage),sid+' 有任务未签收')
            ensure((v=='finish')==(stage==4) and re.fullmatch('[0-9a-f]{40}',g['candidate']),sid+' 候选或决策错误')
            if v=='continue':stage+=1
            else:paused=v
        else:paused=v
    ensure(all(items[k].stage<=stage for k in records),'存在未开放阶段的任务')
    pending=[k for k,t in items.items() if k not in records and t.stage==stage and set(t.needs)<=done]
    selected=[]
    for key in submitted+pending:
        if paused or len(active)+len(selected)>=slots:break
        if items[key].resource in ('desk','bench'):
            if lock:continue
            lock=True
        selected.append(('review' if key in submitted else 'work',key))
    return stage,paused,active,submitted+pending,selected

def brief(t,review=False):
    mode='独立复核。仅写外部证据，禁止改业务代码。核对作者提交，先推导期望，再复跑并注入反例。' if review else (
        '实施。仅可写 '+t.scope+'。先复现负例，提交最小实现和正反测试。')
    return (f'{t.key} {t.name} / {mode}\n'
            f'目录 <绝对路径>  基线 <40位 SHA>  待审 <如适用>  窗口 {t.resource} <总控填写>\n'
            f'依赖 {" ".join(t.needs) or "无"}。先核对树与提交，读 docs/host-plan/LEAD.md、PROTOCOL.md 和相关专题。\n'
            f'交付 {t.deliver}\n验收 {t.test}\n'
            '无窗口不得动 CAD、注册、安装或重构建。只用隔离样本和获准数据，不写用户文档，不外发。'
            '没有外部条件就报告缺口并继续可独立完成的部分。禁止改公共入口和放宽验收。'
            '回传 SHA、文件、复跑命令及退出码、证据位置、已知缺口和下一步。不自行派人。')

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command',choices=['check','next','brief','review','why'])
    parser.add_argument('key',nargs='?')
    parser.add_argument('--slots',type=int,default=3)
    parser.add_argument('--state',type=Path,default=STATE)
    args=parser.parse_args()
    items=cards()
    if args.command=='check':
        for f in ['README.md','LEAD.md','PROTOCOL.md','PILOT.md','SOLIDWORKS.md','CATIA.md','GEOMETRY.md','TASKS.md']:
            ensure((DOC/f).is_file(),'缺 '+f)
        print('5 阶段 45 卡，依赖顺序、独占路径、必备手册有效。')
        return
    if args.command in ('brief','review'):
        print('仅预览，实际许可看 next 和总控的资源窗口。')
        print(brief(items[args.key],args.command=='review'))
        return
    if args.state.exists():
        data=json.loads(args.state.read_text(encoding='utf-8-sig'))
    else:
        ensure(args.state==STATE,'指定台账不存在')
        print('未发现本树台账。仅预览初始队列，请先核对其他工作树。')
        data={'tasks':{},'decisions':{}}
    stage,paused,active,ready,selected=queue(items,data,args.slots)
    print(f'R{stage} {paused or "待验收"} 在岗 {active} 就绪含待审 {len(ready)}')
    if args.command=='why':
        t=items[args.key]
        print(t.key,'阶段未开放' if t.stage>stage else data['tasks'].get(t.key,{}).get('status','未领取'),
              '未签收前置',[d for d in t.needs if data['tasks'].get(d,{}).get('status')!='accepted'])
    elif not selected:
        print('不新增派工。检查暂停、在岗、阻塞和阶段验收。')
    for action,k in selected:
        print(action,k,items[k].name,items[k].resource)
if __name__=='__main__':
    try:main()
    except (ValueError,KeyError,TypeError,AttributeError,OSError) as e:raise SystemExit('BLOCKED '+str(e))

