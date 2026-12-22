"""Графики и диаграмма из сохранённых данных эксперимента."""
import matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
from matplotlib.ticker import NullLocator
import json
from verify import out, rows, check_sizes, check_logs

check_sizes()
check_logs()
plt.rcParams.update({'font.size':12,'font.family':'DejaVu Sans',
                     'axes.spines.top':False, 'axes.spines.right':False})
blue,red,ink='#144F73','#A13C22','#172B39'
def frame():
    fig,ax=plt.subplots(figsize=(8,4.0),layout='constrained')
    ax.set_ylabel('Размер снимка, байт')
    ax.grid(axis='y',color='#D7DFE3')
    ax.set_axisbelow(True)
    return fig,ax

def save(fig,name):
    fig.savefig(out / (name+'.png'),dpi=240,facecolor='white')
    plt.close(fig)

data=rows('sizes.csv',',')
fig,ax=frame()
for kind,style,color in [('G','o-',blue),('PN','s--',red)]:
    group=[r for r in data if r['type']==kind]
    xs=[int(r['n']) for r in group]
    ys=[int(r['bytes']) for r in group]
    ax.plot(xs,ys,style,color=color,lw=2,ms=6,label=kind+'-Counter')
    ax.annotate(str(ys[-1]),(xs[-1],ys[-1]),xytext=(8,-4),textcoords='offset points',color=color)
ax.set(xlabel='Число узлов',xticks=xs,xlim=(0,71),ylim=(0,300))
ax.tick_params(axis='x',labelsize=10)
ax.legend(frameon=False,loc='upper left')
save(fig,'counters')

def fmt(x):
    return f'{x:,}'.replace(',',' ')
fig,ax=frame()
oset=[r for r in data if r['type']=='OR']
ys=[int(r['bytes']) for r in oset]
ax.set_yscale('log')
ax.set(ylim=(8,1000000),xlim=(-.5,4.5),xlabel='Число циклов добавления и удаления')
ax.set_yticks([10**i for i in range(1,7)],[fmt(10**i) for i in range(1,7)])
ax.yaxis.set_minor_locator(NullLocator())
ax.set_xticks(range(len(ys)),[fmt(int(r['cycles'])) for r in oset])
for i,y in enumerate(ys):
    ax.vlines(i,8,y,color=blue,lw=2)
    ax.scatter(i,y,color=blue,s=55)
    ax.annotate(fmt(y),(i,y),xytext=(0,9),textcoords='offset points',ha='center',color=ink)
save(fig,'set')

events=[e for e in rows('trace.tsv') if e['case']=='3']
fig,ax=plt.subplots(figsize=(8,3.8),layout='constrained')
ax.axis('off')
ax.set(xlim=(0,10),ylim=(0,7))
for x,label in [(2.5,'Узел A'),(7.5,'Узел B')]:
    ax.text(x,6.6,label,ha='center',color=ink,fontweight='bold',size=14)
    ax.plot([x,x],[.4,6.25],color='#768A95',lw=1.3)
ax.text(.05,6.6,'Шаг',color=ink)
for y,step in [(5.8,2),(4.7,4),(3.6,5),(2.6,6),(1.6,7),(.6,8)]:
    ax.text(.05,y,str(step),va='center',color=ink)
for step,end,color in [(2,.6,red),(4,2.6,blue),(5,1.6,blue)]:
    e=events[step-1]
    y={2:5.8,4:4.7,5:3.6}[step]
    txt='№'+e['message']+'   '+e['state']
    ax.text(2.35,y,txt,ha='right',va='center',color=color)
    ax.annotate('',xy=(7.5,end),xytext=(2.5,y),arrowprops=dict(arrowstyle='-|>',lw=1.8,color=color,linestyle='--' if step==5 else '-'))
    arrival=next(a for a in events if a['action']=='receive' and a['message']==e['message'])
    ax.text(7.65,end,'№'+e['message']+'  →  '+arrival['state'],va='center',color=color)
ax.text(5.1,5.75,'№ 1 задержан',color=red)
ax.text(5.1,4.85,'№ 3 — копия № 2',color=blue)
save(fig,'delivery')
