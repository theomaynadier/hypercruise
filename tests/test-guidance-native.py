from pathlib import Path
import subprocess
root=Path(__file__).resolve().parents[1]
base=root/'tests/audio-native'
subprocess.run(['java','--module','jdk.compiler/com.sun.tools.javac.Main','--release','11','-d',str(base/'classes'),*[str(x) for x in (base/'src').rglob('*.java')],str(root/'app/src/fr/hypercruise/GuidanceAudio.java')],check=True)
subprocess.run(['java','-cp',str(base/'classes'),'fr.hypercruise.GuidanceAudioTest'],check=True)
