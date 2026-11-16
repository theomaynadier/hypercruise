from pathlib import Path
import subprocess,os
root=Path(__file__).resolve().parents[2];os.chdir(root)
jar=root/'tests/traffic-native/lib/json-20240303.jar';sdk=Path(os.environ.get('HYPER_SDK','/workspace/scratch/8d43df8adc62/tools/android-sdk'));android=sdk/'platforms/android-35/android.jar';out=root/'build/tomtom-test';out.mkdir(parents=True,exist_ok=True)
sources=['app/src/fr/hypercruise/TrafficTomTom.java','app/src/fr/hypercruise/TrafficFlow.java']+[str(p) for p in Path('tests/tomtom-native/src').rglob('*.java')]
subprocess.run(['java','--module','jdk.compiler/com.sun.tools.javac.Main','--release','11','-cp',str(jar)+':'+str(android),'-d',str(out)]+sources,check=True)
subprocess.run(['java','-cp',str(out)+':'+str(jar)+':'+str(android),'fr.hypercruise.TomTomTest'],check=True)

subprocess.run(['java','-cp',str(out)+':'+str(jar)+':'+str(android),'fr.hypercruise.TrafficFlowTest'],check=True)
