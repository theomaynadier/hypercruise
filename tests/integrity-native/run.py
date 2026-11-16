from pathlib import Path
import os,sys,subprocess
root=Path(__file__).resolve().parents[2];os.chdir(root)
sdk=Path(os.environ.get('HYPER_SDK','/workspace/scratch/8d43df8adc62/tools/android-sdk'));jar=sdk/'platforms/android-35/android.jar';out=root/'build/integrity-test';out.mkdir(parents=True,exist_ok=True)
sources=['app/src/fr/hypercruise/BuildIntegrity.java']+[str(p) for p in Path('tests/integrity-native/src').rglob('*.java')]
subprocess.run(['java','--module','jdk.compiler/com.sun.tools.javac.Main','--release','11','-cp',str(jar),'-d',str(out)]+sources,check=True)
subprocess.run(['java','-cp',str(out)+':'+str(jar),'fr.hypercruise.IntegrityTest']+sys.argv[1:],check=True)
