from pathlib import Path
import os,subprocess,urllib.parse,sys
root=Path(__file__).resolve().parents[2];os.chdir(root)
jar=str(root/'tests/traffic-native/lib/json-20240303.jar');out=root/'build/traffic-test';out.mkdir(parents=True,exist_ok=True)
sources=['app/src/fr/hypercruise/TrafficFeed.java']+[str(p) for p in Path('tests/traffic-native/src').rglob('*.java') if p.name!='TrafficProbe.java']
subprocess.run(['java','--module','jdk.compiler/com.sun.tools.javac.Main','--release','11','-cp',jar,'-d',str(out)]+sources,check=True)
cmd=['java'];proxy=os.getenv('HTTPS_PROXY')
if '--live' in sys.argv and proxy:
 u=urllib.parse.urlsplit(proxy);cmd+=['-Dhttps.proxyHost='+u.hostname,'-Dhttps.proxyPort='+str(u.port)]
cmd+=['-cp',str(out)+':'+jar,'fr.hypercruise.TrafficTest','tests/fixtures/traffic28']
if '--live' in sys.argv:cmd+=['live']
subprocess.run(cmd,check=True)
