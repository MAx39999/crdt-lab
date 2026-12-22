"""Независимый расчёт размеров и проверка журналов. Только стандартная библиотека."""
from pathlib import Path
import csv
import json
import sys
from collections import defaultdict

out = Path(sys.argv[1] if len(sys.argv)>1 else 'results')
def rows(name, sep='\t'):
    with (out / name).open(encoding='utf-8', newline='') as f:
        return list(csv.DictReader(f, delimiter=sep))

def check_sizes():
    data = rows('sizes.csv', ',')
    cases = {(t,n,'') for t in ('G','PN') for n in (2,4,8,16,32,64)}
    cases |= {('OR',2,str(m)) for m in (0,10,100,1000,10000)}
    for row in data:
        t, n = row['type'], int(row['n'])
        cases.remove((t,n,row['cycles']))
        if t=='OR':
            m=int(row['cycles'])
            tags=[[0,i] for i in range(1,m+1)]
            obj={'a':[['x',tag] for tag in tags], 't':tags}
            assert int(row['adds'])==int(row['tombstones'])==m
            expected=15 if not m else 13+16*m+2*sum(len(str(i)) for i in range(1,m+1))
        else:
            obj=[1]*n if t=='G' else {'p':[1]*n,'n':[1]*n}
            expected=2*n+1 if t=='G' else 4*n+13
        assert int(row['value'])==(n if t=='G' else 0)
        assert expected==len(json.dumps(obj,separators=(',',':')).encode())==int(row['bytes']),row
    assert not cases
    print(len(data), 'размеров подтверждены')

def check_logs():
    # Эталон получается из локальных операций. Для OR-Set выписаны
    # удалённые метки каждого сценария из условия задачи.
    cases=defaultdict(list)
    for row in rows('trace.tsv'):
        cases[int(row['case'])].append(row)
    summary=rows('scenarios.tsv')
    assert [int(r['case']) for r in summary]==sorted(cases)==list(range(1,8))
    for result in summary:
        case=int(result['case'])
        events=cases[case]
        n=3 if case==7 else 2
        p,neg=[0]*n,[0]*n
        adds=[]
        serial=[0]*n
        last={}
        pending={}
        assert len(events)==int(result['events'])
        for step,e in enumerate(events,1):
            assert int(e['step'])==step
            i=int(e['node'])
            last[i]=json.loads(e['state'])
            op=e['action']
            mid=e['message']
            if op[0] in '+-':
                (p if op[0]=='+' else neg)[i]+=int(op[1:])
            if op=='add("x")':
                serial[i]+=1
                adds.append(['x',[i,serial[i]]])
            if op.startswith('copy'):
                assert pending[op[5:-1]]==(i,int(e['peer']))
            if op=='send' or op.startswith('copy'):
                assert mid not in pending
                pending[mid]=(i,int(e['peer']))
            if op=='receive':
                assert pending.pop(mid)==(int(e['peer']),i)
            if op=='lose':
                assert pending.pop(mid)==(i,int(e['peer']))
        assert not pending
        expected=p
        if case==4:
            expected={'p':p,'n':neg}
        if case in (5,6):
            expected={'a':adds,'t':[[0,1]] if case==5 else [[0,1],[1,1]]}
        assert json.loads(result['final_state'])==expected
        assert all(last[i]==expected for i in range(n))
    print(len(summary), 'итоговых состояний подтверждены')

if __name__=='__main__':
    if not __debug__:
        sys.exit('Запустите Python без флага -O')
    check_sizes()
    check_logs()
