import os,json,time,hashlib,subprocess
from pathlib import Path
os.environ['OMP_NUM_THREADS']='2'
os.environ['ORT_DISABLE_TELEMETRY']='1'
import onnxruntime as ort,numpy as np,soundfile as sf
ort.disable_telemetry_events()
from kokoro_onnx import Kokoro
r=Path('/workspace/scratch/8d43df8adc62');p=r/'voice-project/Hypercruise-0.8.27-VOICE/app/assets/voice/fr';tools=r/'voice-tools';c=json.loads((p/'catalog.json').read_text())
s=ort.SessionOptions();s.intra_op_num_threads=2;s.inter_op_num_threads=1
session=ort.InferenceSession(str(tools/'kokoro-v1.0.int8.onnx'),sess_options=s,providers=['CPUExecutionProvider']);k=Kokoro.from_session(session,str(tools/'voices-v1.0.bin'))
start=time.time()
for n,(name,item) in enumerate(c['clips'].items(),1):
 out=p/item['file'];wav=tools/'current.wav'
 if not out.exists():
  a,sr=k.create(item['text'],voice='ff_siwis',speed=1.02,lang='fr-fr')
  # Bound silence, normalize consistently and use short click-free fades.
  a=np.asarray(a);hot=np.flatnonzero(abs(a)>.003)
  if hot.size:a=a[max(0,hot[0]-int(.05*sr)):min(len(a),hot[-1]+int(.11*sr))]
  peak=float(np.max(np.abs(a)));assert peak>.01
  a=a*(.87/peak);fade=min(int(.008*sr),len(a)//2);a[:fade]*=np.linspace(0,1,fade);a[-fade:]*=np.linspace(1,0,fade)
  sf.write(wav,a,sr,subtype='PCM_16')
  subprocess.run(['ffmpeg','-nostdin','-y','-v','error','-i',str(wav),'-c:a','libvorbis','-q:a','4',str(out)],check=True)
  item['durationSeconds']=round(len(a)/sr,4)
 else:
  info=sf.info(out);item['durationSeconds']=round(info.duration,4)
 item['sha256']=hashlib.sha256(out.read_bytes()).hexdigest();item['bytes']=out.stat().st_size
 if n%10==0 or name=='preview':print('VOICE',n,'/',len(c['clips']),name,'elapsed',round(time.time()-start),flush=True)
 (p/'catalog.json').write_text(json.dumps(c,ensure_ascii=False,indent=2)+'\n')
print('VOICE_COMPLETE',sum(x['bytes'] for x in c['clips'].values()),round(time.time()-start),flush=True)
