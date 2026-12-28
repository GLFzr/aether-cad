import unittest
import hashlib
import plan
import example

class Scheduling(unittest.TestCase):
    def setUp(self):
        self.items=plan.cards()
        self.s=example.read('state.empty.json')
        self.rows=self.s['tasks']
        self.gates=self.s['decisions']

    def queue(self,n=3):
        return plan.queue(self.items,self.s,n)

    def record(self,key,mode='accepted'):
        self.rows[key]=dict(status=mode,author='a'+key,reviewer='q'+key,base='a'*40,sha='b'*40,
                            reviewed_sha='b'*40,proof='test',tree='test',note='pause test')
        return self.rows[key]

    def stage(self,num):
        for i in range(1,10):self.record(f'R{num}{i}')
        self.gates['R'+str(num)]=dict(decision='finish' if num==4 else 'continue',owner='lead',
                                       candidate='c'*40,proof='test')

    def test_first_batch(self):
        self.assertEqual([k for _,k in self.queue()[-1]],['R01','R02','R03'])
        self.assertEqual(len(self.queue(12)[-1]),9)
        for k,t in self.items.items():
            self.assertIn(t.scope,plan.brief(t))
            self.assertIn(t.test,plan.brief(t,True))

    def test_parallel_refill(self):
        self.record('R01','blocked')
        self.record('R02','submitted')
        self.record('R03','running')
        self.assertEqual(self.queue()[-1],[('review','R02'),('work','R04')])
        self.assertFalse(self.queue(1)[-1])

    def test_review(self):
        r=self.record('R01')
        r['reviewer']=r['author']
        with self.assertRaises(ValueError):self.queue()
        r['reviewer']='q'
        r['reviewed_sha']='e'*40
        with self.assertRaises(ValueError):self.queue()

    def test_unopened(self):
        self.record('R11')
        with self.assertRaises(ValueError):self.queue()
        self.stage(0)
        self.record('R17')
        self.queue()
        self.rows.pop('R11')
        with self.assertRaises(ValueError):self.queue()

    def test_gate(self):
        self.stage(0)
        self.rows.pop('R01')
        with self.assertRaises(ValueError):self.queue()
        self.gates['R0']['decision']='hold'
        self.assertFalse(self.queue()[-1])

    def test_resource(self):
        self.stage(0);self.stage(1)
        take=self.queue(9)[-1]
        self.assertIn(('work','R21'),take)
        self.assertNotIn(('work','R26'),take)
        self.record('R21','running');self.record('R26','running')
        with self.assertRaises(ValueError):self.queue()

    def test_entire_graph(self):
        for slots in (1,3,9):
            self.s['tasks'].clear()
            self.s['decisions'].clear()
            for num in range(5):
                for _ in range(20):
                    batch=self.queue(slots)[-1]
                    if not batch:break
                    for mode,key in batch:
                        self.assertEqual(self.items[key].stage,num)
                        self.record(key,'accepted' if mode=='review' else 'submitted')
                self.assertEqual(sum(r['status']=='accepted' for r in self.rows.values()),9*(num+1))
                self.stage(num)
            self.assertEqual(self.queue()[1],'finish')

    def test_invalid_task(self):
        source=(plan.DOC/'TASKS.md').read_text(encoding='utf-8-sig')
        for bad in (source.replace('R04 | tools/host_review/reader/','R19 | tools/host_review/reader/'),
                    source.replace('tools/host_review/rules/','tools/host_review/reader/extra/'),
                    source.replace('tools/host_review/rules/','tools/../rules/')):
            with self.assertRaises(ValueError):plan.cards(bad)

class Evidence(unittest.TestCase):
    def setUp(self):
        self.index=example.read('files.json')
        self.obs=example.read('observations.json')

    def result(self):
        return example.verdict(self.obs,self.index,'sw-B','ae-C',6)[0]

    def test_rehearse(self):
        self.assertEqual(len(self.obs),9)
        self.assertEqual(self.obs['sw-B']['cyl_faces'],10)
        self.assertEqual(self.obs['ae-C']['cyl_faces'],5)
        cases=example.read('cases.json')
        self.assertEqual(len(cases),12)
        for case in cases:
            self.assertEqual(example.verdict(self.obs,self.index,*case['args'])[0],case['expected'])

    def test_missing(self):
        self.obs['ae-C']['sha256']='0'*64
        self.assertEqual(self.result(),'review')
        del self.obs['ae-C']
        self.assertEqual(self.result(),'review')

    def test_nonfinite(self):
        self.obs['ae-C']['residual_mm3']=float('nan')
        self.assertEqual(self.result(),'review')
        self.obs['ae-C']['residual_mm3']=1
        self.assertEqual(self.result(),'block')

    def test_changed_mount(self):
        self.obs['ae-C']['axes'][0][0]+=1
        self.assertEqual(self.result(),'block')

    def test_request_chain(self):
        def h(key):
            return hashlib.sha256((example.SAMPLES/(key+'.json')).read_bytes()).hexdigest()
        req,report,receipt=[example.read(n+'.json') for n in ('request','report','receipt')]
        self.assertEqual(req['before_sha256'],self.index['sw-B']['sha256'])
        self.assertEqual(req['after_sha256'],self.index['ae-C']['sha256'])
        for r in (req,report,receipt):
            self.assertTrue(r['training'])
            self.assertEqual(r['job_id'],req['job_id'])
        self.assertEqual(req['order_sha256'],h('order'))
        self.assertEqual(receipt['report_sha256'],h('report'))
        self.assertEqual(report['request_sha256'],h('request'))
        self.assertEqual(receipt['request_sha256'],h('request'))
        self.assertEqual(report['file_status'],'review')
        self.assertEqual(report['native_status'],'review')

if __name__=='__main__':unittest.main()
