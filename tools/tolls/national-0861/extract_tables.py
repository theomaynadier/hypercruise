from pathlib import Path
import json,re,pdfplumber,collections
P=Path(__file__).parent
esc_names=['LA SAULCE','SISTERON NORD','SISTERON SUD','AUBIGNOSC','PEYRUIS','LA BRILLANNE','MANOSQUE','ST PAUL LEZ DURANCES','PERTUIS','AIX A51','CARNOULES','ORIGINE A57 TOULON','TOULON OUEST','SIX FOURS','OLLIOULES','BANDOL','LE CASTELLET','LA CIOTAT','CASSIS','LA BEDOULE','AUBAGNE EST','GEMENOS','AURIOL','PAS DE TRETS','BELCODENE','ORIGINE A8','LE CANNET DE MEYREUIL','POURRIERES','SAINT MAXIMIN','BRIGNOLES','CANNET DES MAURES','LE MUY','PUGET SUR ARGENS','FREJUS OUEST','MANDELIEU','MOUGINS','ANTIBES','CAGNES OUEST','CAGNES EST','ST LAURENT','NICE OUEST','CARROS','NICE ST ISIDORE','NICE EST','MONACO','LA TURBIE','BEAUSOLEIL','MENTON']
col_names=esc_names[:10]+esc_names[11:34]+['LES ADRETS']+esc_names[34:]
rows=[]
with pdfplumber.open(P.parent/'ESCOTA-guide.pdf') as f:
 cells=collections.defaultdict(list)
 for c in f.pages[6].chars:
  if abs(c['height']-5.9109)>.02:continue
  i=round((c['top']-161.6497288)/12.889)+1;j=round(((c['x0']+c['x1'])/2-20.2636)/11.5998)
  if 0<=j<i<len(esc_names):cells[i,j].append(c)
 for (i,j),chars in cells.items():
  value=''.join(c['text'] for c in sorted(chars,key=lambda c:c['x0'])).strip()
  if re.fullmatch(r'\d+(?:,\d+)?',value):rows.append(dict(source='ESCOTA-guide-C1',a='ESC|'+col_names[j],b='ESC|'+esc_names[i],cents=round(float(value.replace(',','.'))*100)))
# Parse SAPN with cell coordinates: retain gaps in the triangular table.
with pdfplumber.open(P.parent/'SAPN.pdf') as f:
 p=f.pages[1];words=p.extract_words();lines=p.extract_text_lines()
 for lo,hi,first in [(140,230,'LE HAVRE / A131'),(295,510,'CAEN')]:
  prior=[];base=None;step=None
  for line in [l for l in lines if lo<=l['top']<hi]:
   row=sorted([w for w in words if abs(w['top']-line['top'])<1.4],key=lambda w:w['x0']);vals=[];i=0
   while i<len(row) and re.fullmatch(r'\d+,\d+',row[i]['text']):vals.append(row[i]);i+=1
   label=' '.join(w['text'] for w in row[i:]);label=re.sub(r' N°.*','',label).strip()
   if not label or label.startswith(('TARIFS','AUTOROUTE','CLASSE','A13','A29')):continue
   # Only the station labels are rows, including blank-price intermediate exits.
   if not vals and not (label.startswith(('LE HAVRE','CAEN','LA HAIE','TOUTAINVILLE','TANCARVILLE','BONNI'))):continue
   if not prior:label=first
   if vals and base is None:base=(vals[0]['x0']+vals[0]['x1'])/2
   if len(vals)>1 and step is None:step=(vals[1]['x0']+vals[1]['x1'])/2-base
   for v in vals:
    col=round(((v['x0']+v['x1'])/2-base)/(step or 16))
    if 0<=col<len(prior):rows.append(dict(source='SAPN.pdf',a='SAPN|'+prior[col],b='SAPN|'+label,cents=round(float(v['text'].replace(',','.'))*100)))
   prior.append(label)
  print('SAPN labels',prior)
(P/'extra-matrix-rows.json').write_text(json.dumps(rows,ensure_ascii=False,indent=2));(P/'esc-names.json').write_text(json.dumps(esc_names));print('rows',collections.Counter(r['source'] for r in rows))
