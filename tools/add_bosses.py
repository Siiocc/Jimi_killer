"""Add boss/npc data to data/items.json from the decrypted regulation (nightreign-ct/work)."""
import sys, json, pickle, struct
W = 'D:/Documents/NC/nightreign-ct'
sys.path.insert(0, W + '/tools')
import paramdef, souls
van, mod = pickle.load(open(W + '/work/reg.pkl', 'rb'))
fz = pickle.load(open(W + '/work/fmg_zh.pkl', 'rb'))
names = {}
for k in ('NpcName.fmg', 'NpcName_dlc01.fmg'): names.update(fz.get(k, {}))
o = paramdef.offsets(W + '/work/defs/NpcParam.xml')
P = lambda d, n: d[[x for x in d if x.endswith('\\' + n + '.param')][0]]
nb = P(mod, 'NpcParam'); tb = P(mod, 'NpcThinkParam')
think = sorted(r[0] for r in souls.param_rows(tb))
thinkset = set(think)
rows = {}
for rid, doff, _ in souls.param_rows(nb):
    rows[rid] = dict(team=nb[doff + o['teamType'][0]], hp=struct.unpack_from('<I', nb, doff + o['hp'][0])[0])
def think_for(pid):
    if pid in thinkset: return pid
    m = pid // 10000
    c = [t for t in think if t // 10000 == m]
    return c[0] if c else None
def group(pid, team):
    m = pid // 10000
    if 7500 <= m < 7700: return '黑夜之王'
    if 7700 <= m < 8000: return '深夜 BOSS'
    if team in (7, 33): return '野外 BOSS'
    return '精英 / 敌人'
npc_names = sorted([k - 900000000, v] for k, v in names.items() if 900000000 <= k < 1000000000)
by_model = {}
for k, v in npc_names:
    by_model.setdefault(k // 1000, v)
bosses, seen = [], set()
for k, name in npc_names:
    pid = k * 10
    if pid not in rows: continue
    t = think_for(pid)
    if t is None: continue
    r = rows[pid]
    bosses.append([pid, t, name, group(pid, r['team']), r['hp']]); seen.add(pid)
models_done = {p // 10000 for p in seen}
for pid in sorted(rows):
    r = rows[pid]
    if r['team'] not in (7, 33) or pid // 10000 in models_done or pid < 10000000: continue
    t = think_for(pid)
    if t is None: continue
    m = pid // 10000
    nm = by_model.get(m)
    bosses.append([pid, t, f'{nm}（c{m:04d}）' if nm else f'未命名 BOSS c{m:04d}', group(pid, r['team']), r['hp']])
    models_done.add(m)
order = ['黑夜之王', '深夜 BOSS', '野外 BOSS', '精英 / 敌人']
bosses.sort(key=lambda b: (order.index(b[3]), b[0]))
p = 'data/items.json'
d = json.load(open(p, encoding='utf-8'))
d['bosses'] = bosses
d['npc_names'] = npc_names
json.dump(d, open(p, 'w', encoding='utf-8'), ensure_ascii=False, separators=(',', ':'))
from collections import Counter
print(len(bosses), Counter(b[3] for b in bosses), len(npc_names))
