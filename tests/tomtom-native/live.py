from pathlib import Path
import os,subprocess,urllib.parse
root=Path(__file__).resolve().parents[2];os.chdir(root)
subprocess.run(['python3','tests/tomtom-native/run.py'],check=True)
cmd=['java'];u=urllib.parse.urlsplit(os.environ['HTTPS_PROXY']);cmd+=['-Dhttps.proxyHost='+u.hostname,'-Dhttps.proxyPort='+str(u.port)]
cmd+=['-cp','build/tomtom-test:tests/traffic-native/lib/json-20240303.jar:/workspace/scratch/8d43df8adc62/tools/android-sdk/platforms/android-35/android.jar','fr.hypercruise.TomTomLive'];subprocess.run(cmd,check=True)
