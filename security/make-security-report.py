from pathlib import Path
import json,statistics,hashlib,sys
from xml.sax.saxutils import escape
from reportlab.platypus import SimpleDocTemplate,Paragraph,Spacer,Table,TableStyle,PageBreak,KeepTogether
from reportlab.lib import colors
from reportlab.lib.styles import getSampleStyleSheet,ParagraphStyle
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.lib.enums import TA_LEFT
ROOT=Path(__file__).resolve().parents[1]
def data(p):return json.loads((ROOT/p).read_text())
audit=data('evidence/final/audit.json');perf=data('evidence/final/performance.json');memory=data('evidence/final/memory.json');native=data('evidence/native/performance.json')
assert audit['passed'] and all(x['passed'] for x in data('evidence/tests-final/results.json'))
assert len(data('evidence/tests-source/results.json'))==9 and all(x['passed'] for x in data('evidence/tests-source/results.json'))
assert data('evidence/final/equivalence.json')['passed'] and data('evidence/final/tamper-test.json')['passed']
assert perf['numericResultEqual'] and data('evidence/final/rebuilt-staging.json')['passed']
for jar in ['input','r8']:
 assert 'PASS 40' in (ROOT/('evidence/native/'+jar+'-policy.log')).read_text()
 assert 'PASS reflective' in (ROOT/('evidence/native/'+jar+'-reflection.log')).read_text()
output=Path(sys.argv[1]) if len(sys.argv)>1 else ROOT/'output/Hypercruise-0.8.26-rapport-securite.pdf';output.parent.mkdir(exist_ok=True)
pdfmetrics.registerFont(TTFont('DJ','/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf'));pdfmetrics.registerFont(TTFont('DJB','/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf'))
navy=colors.HexColor('#112B3C');mint=colors.HexColor('#2BBF96');grey=colors.HexColor('#EDF2F4');ink=colors.HexColor('#243746');muted=colors.HexColor('#586D7A')
styles=getSampleStyleSheet();styles.add(ParagraphStyle(name='BodyX',fontName='DJ',fontSize=9.4,leading=14,textColor=ink,spaceAfter=9));styles.add(ParagraphStyle(name='SmallX',parent=styles['BodyX'],fontSize=8,leading=11));styles.add(ParagraphStyle(name='H1X',fontName='DJB',fontSize=25,leading=30,textColor=navy,spaceAfter=15));styles.add(ParagraphStyle(name='H2X',fontName='DJB',fontSize=13,leading=18,textColor=navy,spaceBefore=10,spaceAfter=8));styles.add(ParagraphStyle(name='Kicker',fontName='DJB',fontSize=9,leading=12,textColor=mint,spaceAfter=12))
story=[]
def p(s,style='BodyX'):return Paragraph(s,styles[style])
def add(s,style='BodyX'):story.append(p(s,style))
def title(n,t):add('HYPERCRUISE / 0.8.26 HARDENED / '+n,'Kicker');add(t,'H1X')
def table(rows,widths=None,header=True):
 t=Table([[p(escape(str(v)),'SmallX') for v in row] for row in rows],colWidths=widths or [145,330],hAlign='LEFT',repeatRows=1 if header else 0)
 ts=[('VALIGN',(0,0),(-1,-1),'TOP'),('LEFTPADDING',(0,0),(-1,-1),9),('RIGHTPADDING',(0,0),(-1,-1),9),('TOPPADDING',(0,0),(-1,-1),8),('BOTTOMPADDING',(0,0),(-1,-1),8),('LINEBELOW',(0,0),(-1,0),1,mint)]
 if header:ts += [('BACKGROUND',(0,0),(-1,0),grey)]
 ts += [('LINEBELOW',(0,1),(-1,-1),.35,grey)]
 t.setStyle(TableStyle(ts));story.append(t);story.append(Spacer(1,12))
def page():story.append(PageBreak())
def pct(a,b):return f'{(b/a-1)*100:+.2f} %'
def ms(x):return f'{x:.3f} ms'
def footer(c,d):
 c.saveState();c.setStrokeColor(mint);c.setLineWidth(1);c.line(40,40,555,40);c.setFont('DJ',8);c.setFillColor(muted);c.drawString(40,26,'Hypercruise | Rapport de compilation et de sécurité | 19 octobre 2026');c.drawRightString(555,26,str(d.page));c.restoreState()
title('01','Une version durcie,\nune référence préservée')
add('Compilation effectuée localement à partir de la sauvegarde privée 0.8.25. La référence a été reconstruite : toutes les entrées ZIP de son APK sont identiques octet pour octet à la version stable. La référence et sa sauvegarde n’ont pas été écrasées.')
table([['Résultat','État vérifié'],['APK final','0.8.26 HARDENED - signé avec la clé stable 0.8.25'],['Identité Android','fr.hypercruise.app - versionCode 35 (ancien : 34)'],['Compatibilité déclarée','Android 9 minimum (API 28), cible API 35'],['Protection activée','R8 release + Terser prudent + javascript-obfuscator sélectif'],['Contrôles finaux',f"Signature, manifeste, DEX, ZIP, alignement et {audit['protectedResources']} ressources protégées"],['Exécution Android','Aucun appareil ni émulateur utilisé. Installation et lancement non testés.']])
add('Portée du résultat','H2X');add('L’identité de signature et l’incrément de version sont compatibles avec une mise à jour de l’APK 0.8.25 produit dans cette session. Cette vérification cryptographique ne constitue pas une installation réussie sur téléphone.')
add('Empreinte SHA-256 de l’APK final','H2X');h=audit['sha256'];add(h[:32]+'<br/>'+h[32:],'SmallX')
add('Le mot « HARDENED » décrit les protections activées ; il ne garantit pas une résistance absolue à l’analyse ou à la modification. Le code exécuté sur un appareil reste observable et extractible.')
page();title('02','Protections réellement activées')
table([['Couche','Configuration retenue'],['Android / R8',f"Release, suppression du code inutilisé, optimisation et renommage. {audit['renamedClasses']} classes renommées dans le mapping final. Aucune substitution par D8."],['Règles keep','Activité de lancement ; méthodes publiques annotées JavascriptInterface ; classe et constructeur KinematicModel appelés par le nom du profil BRF. Conservation du package btools.router pour l’accès au constructeur. Pas de conservation générale de tous les membres du moteur.'],['Terser 5.36.0','Code mort, debugger, booléens, conditions, comparaisons, évaluation et variables inutilisées ; une passe. Renommage interne ; interfaces et propriétés publiques conservées. Pas de transformations unsafe.'],['javascript-obfuscator 4.1.1','Deux modules : toll-cost.js et route-selector.js. core.js et local-planner.js conservent Terser renforcé ; l’obfuscation supplémentaire de leurs boucles a été écartée après mesure. Noms internes mangled-shuffled, chaînes échappées, résultat compact et graine fixe. Globals et propriétés publiques préservés.'],['Intégrité locale','Certificat public stable vérifié au démarrage ; contrôle SHA-256 des 20 ressources JS/HTML/CSS de premier niveau lors de leur chargement. Aucune dépendance réseau pour ces contrôles.'],['Paramètres release','debuggable=false, allowBackup=false, usesCleartextTraffic=false. Débogage WebView explicitement désactivé ; accès fichiers et contenu désactivé ; contenu mixte interdit.']])
add('Secrets et limites de couverture','H2X');add('L’audit compare l’APK aux octets du mot de passe et du keystore utilisés, cherche les fichiers de clés, les sources, les source maps et plusieurs formats de jetons. Aucun résultat détecté. Cette analyse ne prouve pas l’absence de tout secret inconnu. Aucun secret de signature n’est embarqué ; seul le certificat public est épinglé.')
add('Les ressources tierces, les données routières, les interfaces et la logique métier restent fonctionnellement compatibles avec la référence. Les 20 ressources contrôlées ne représentent pas une vérification cryptographique de chaque donnée externe ou de chaque fichier tiers.')
page();title('03','Tests et incidents de validation')
table([['Contrôle exécuté','Résultat / portée'],['Suites recommandées sur sources','9 / 9 PASS, dont les 65 contrôles de tarifs, coûts, trajets mixtes, choix et évitements.'],['JavaScript extrait de l’APK final','8 / 8 PASS : UI, navigation, exports, recalcul, caméra, mouvement, limitation et HUD. Les doublures DOM et Android sont conservées.'],['Comparaison différentielle',str(data('evidence/final/equivalence.json')['checks'])+' assertions PASS contre les ressources de la 0.8.25 : exports, carburant, coûts, péages, sélecteur, calibrage, évitements, Extremiling et adaptateur de géométrie.'],['Profils Java natifs','40 contrôles PASS avant et après R8 en sortie classfile : vitesses, restrictions et métadonnées. Instanciation du modèle BRF par réflexion : PASS avant et après.'],['Contrôles de l’APK livré','Signature v3, certificat identique, manifeste, DEX lisible et sommes internes, ZIP, alignement et ressources attendues : PASS. Renommage R8 constaté dans le mapping final.'],['Modification volontaire','Une copie avec une ressource JS modifiée est rejetée par apksigner. Test négatif exécuté ; aucune clé supplémentaire créée.'],['Installation / GPS matériel','Non exécutés : aucun appareil ni émulateur. Pas d’essai routier, pas de rendu WebView réel, pas de nouveau calcul complet sur les cartes RD5.']])
add('Incidents diagnostiqués','H2X');add('Un test de recalcul sur l’APK R8 a dépassé le délai initial de 50 secondes ; il passe à la relance avec 180 secondes. La comparaison différentielle initiale avait un chargement incomplet des dépendances et confondait un plan sauvegardé avec une géométrie : le banc a été corrigé. Une somme de benchmark pouvait devenir non numérique ; les mesures retenues exigent désormais un résultat fini et égal.')
add('La sortie R8 classfile de test nécessitait les bibliothèques JVM pour LambdaMetafactory et StringConcatFactory, absentes du seul android.jar. Elles ont été fournies depuis Java 17 ; les contrôles natifs et de réflexion passent. La compilation Android DEX n’a pas été remplacée par une compilation JVM.')
add('Une comparaison binaire avec un répertoire expérimental partiel a échoué : ce répertoire provenait d’un essai interrompu avant la fin des transformations. Le staging a été régénéré entièrement et ses 20 ressources correspondent ensuite exactement à l’APK final. Les mesures finales utilisent exclusivement les ressources extraites de l’APK livré.<br/><br/>Les tests historiques propres aux anciennes versions restent dans la sauvegarde. Ils ne sont pas assimilés aux neuf suites courantes recommandées par le README de la référence.')
page();title('04','Performances : mesures et limites')
rows=[['Mesure locale','0.8.25','0.8.26','Écart']]
for key,label in [('init','Initialisation JS (VM)'),('routing','Coûts + sélection JS'),('initCpu','CPU initialisation JS'),('routingCpu','CPU coûts + sélection')]:
 if key in perf['metrics']:
  v=perf['metrics'][key];rows.append([label,ms(v['baselineMedianMs']),ms(v['candidateMedianMs']),f"{v['deltaPercent']:+.2f} %"])
rows.append(['Taille APK',f"{audit['baselineSizeBytes']/1e6:.3f} Mo",f"{audit['sizeBytes']/1e6:.3f} Mo",pct(audit['baselineSizeBytes'],audit['sizeBytes'])])
for key,label in [('heapBytesPerContext','Heap V8 / contexte')]:
 x=memory['baseline'][key];y=memory['candidate'][key];rows.append([label,f'{x/1024:.1f} Kio',f'{y/1024:.1f} Kio',pct(x,y)])
table(rows,[170,102,102,101])
add('Méthode reproductible','H2X');add('41 échantillons alternés par version, après échauffement, médianes. Initialisation de sept modules moteur dans Node VM. Calcul : trois itérations de carburant, coûts et sélection sur une géométrie de référence réduite à environ 20 points pour borner la charge. Les résultats numériques sont comparés. La mémoire est un proxy V8 après GC, sur 16 contextes, avec trois processus par version ; elle ne mesure pas le heap Android.')
add('Le proxy de heap est légèrement supérieur et variable selon le processus. Le seuil de 5 % n’est pas démontré pour la mémoire Android, qui n’est pas mesurée.<br/><br/>Ces chiffres n’évaluent ni le temps d’ouverture de l’application Android, ni le coût réel du contrôle de signature sur téléphone, ni la stabilité de la WebView, ni un calcul de graphe RD5. Les durées murales du serveur varient ; les temps CPU sont indiqués séparément. L’objectif de moins de 5 % est un objectif sur les tests locaux, pas une garantie sur le téléphone.')
x=native['input'];y=native['r8'];add('Mesure Java complémentaire','H2X');add(f"Neuf processus JVM par variante pour les 40 contrôles de profils : médianes {x['medianMs']:.1f} ms avant R8 et {y['medianMs']:.1f} ms après R8. Échantillons avant : {min(x['samplesMs']):.0f} à {max(x['samplesMs']):.0f} ms ; après : {min(y['samplesMs']):.0f} à {max(y['samplesMs']):.0f} ms. Forte variabilité : ces chiffres ne démontrent pas un gain de vitesse de l’application.")
page();title('05','Choix écartés et risques résiduels')
rows=[['Transformation','Décision et observation locale']]
for name,label,why in [('strings','Tableau de chaînes','Décodage à l’exécution écarté'),('flattening','Control-flow flattening','Coût d’initialisation écarté'),('dead','Dead-code injection','Surcoût de calcul écarté'),('identifiers','Renommage hexadécimal + compression initiale','Configuration prudente préférée'),('compact','Compression initiale + noms courts','Configuration prudente préférée'),('conservative','Obfuscation de quatre modules','Écartée après mesure sur APK : calcul CPU +9,4 %')]:
 d=data('evidence/incidents/four-modules-performance.json') if name=='conservative' else data('evidence/js/'+name+'-performance.json');v=d['metrics'];rows.append([label,f"{why}. Initialisation {v['init']['deltaPercent']:+.1f} % ; calcul {v['routing']['deltaPercent']:+.1f} %. Mesures exploratoires sur le serveur."])
table(rows)
add('Encodage base64 / RC4 des chaînes','H2X');add('Non activé : ces options ajoutent un décodeur exécuté par le client et ne créent pas de secret durable. Le tableau de chaînes simple produit déjà un fort ralentissement ; ajouter un encodage a été écarté sans prétendre qu’un benchmark de base64 ou RC4 a été exécuté.')
add('Ce qui reste possible','H2X');add('Extraction du JavaScript et des profils, observation des entrées et sorties, décompilation d’un DEX obfusqué, instrumentation sur appareil contrôlé et neutralisation des contrôles d’intégrité par un analyste. Les chaînes échappées et le renommage compliquent la lecture, sans constituer un chiffrement. Aucun anti-débogage intrusif, verrou réseau ou contrôle en ligne n’a été ajouté.')
add('Signature et sauvegarde privée','H2X');add('La clé 0.8.25 a été réutilisée. Aucune clé n’a été générée ni envoyée à un hébergeur de code. La nouvelle sauvegarde contient les sources, tests, configurations, lockfile, mapping privé et preuves ; elle exclut le keystore et son mot de passe. Ceux-ci restent dans la sauvegarde privée 0.8.25 déjà conservée. Les restaurer localement est nécessaire pour les futures compilations.')
add('Les licences et mentions des composants tiers, dont BRouter, sont conservées. Le durcissement ne modifie pas leur origine ni leur licence. Seul l’APK est destiné à être partagé ; la sauvegarde et le mapping restent privés.')
doc=SimpleDocTemplate(str(output),pagesize=(595.28,841.89),rightMargin=50,leftMargin=50,topMargin=48,bottomMargin=57,title='Hypercruise 0.8.26 - Rapport de sécurité',author='Hypercruise')
doc.build(story,onFirstPage=footer,onLaterPages=footer)
print(output)
