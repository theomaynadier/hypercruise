package btools.router;
import java.io.File;
import java.lang.reflect.Field;
import java.util.HashMap;
import java.util.Map;
import btools.expressions.*;
public class ThermalChecks {
 static KinematicModel model;
 static KinematicPath path(double speed) throws Exception {
  KinematicPath p=new KinematicPath();p.resetState();
  Field e=KinematicPath.class.getDeclaredField("ekin");e.setAccessible(true);e.setDouble(p,0.5*model.totalweight*speed*speed);return p;
 }
 static double fuel(KinematicPath p) {return p.getTotalEnergy()/model.thermalFuelJoulesPerLiter;}
 static void check(boolean condition,String label) {if(!condition)throw new AssertionError(label);System.out.println("PASS "+label);}
 public static void main(String[] args) throws Exception {
  BExpressionMetaData meta=new BExpressionMetaData();
  BExpressionContextWay way=new BExpressionContextWay(meta);
  BExpressionContextNode node=new BExpressionContextNode(meta);
  meta.readMetaData(new File(args[0]));node.setForeignContext(way);
  Map<String,String> params=new HashMap<>();params.put("vmax","75");params.put("avoid_motorways","1");params.put("avoid_toll","1");
  way.parseFile(new File(args[1]),"global",params);node.parseFile(new File(args[1]),"global",params);
  model=new KinematicModel();model.init(way,node,params);check(model.thermalFuelModel,"thermal mode enabled");
  int[] tags=way.createNewLookupData();way.addLookupValue("highway","secondary",tags);way.addLookupValue("maxspeed","80",tags);way.addLookupValue("surface","asphalt",tags);way.evaluate(false,way.encode(tags));
  KinematicPath flat=path(75/3.6);flat.evolveDistance(model,10000,0,model.f_air);double flatFuel=fuel(flat);
  check(Math.abs(flatFuel-0.35)<0.000001,"assumed calibration flat75 equals3.5L/100");
  KinematicPath up=path(75/3.6);up.evolveDistance(model,10000,100,model.f_air);double upFuel=fuel(up);
  check(upFuel>flatFuel,"positive grade increases fuel");
  KinematicPath down=path(75/3.6);down.evolveDistance(model,10000,-1000,model.f_air);double downFuel=fuel(down);
  check(downFuel>=0&&downFuel<flatFuel,"downhill reduces fuel without negative consumption");
  check(Math.abs(downFuel-.7*(10000/(75/3.6))/3600)<0.000001,"coasting uses declared provisional idle floor");
  KinematicPath continuous=path(0),stops=path(0);
  Field e=KinematicPath.class.getDeclaredField("ekin");e.setAccessible(true);
  for(int i=0;i<10;i++){continuous.evolveDistance(model,1000,0,model.f_air);e.setDouble(stops,0);stops.evolveDistance(model,1000,0,model.f_air);}
  check(fuel(stops)>fuel(continuous),"repeated relaunches cost more than continuous driving");
  KinematicPath one=path(75/3.6),split=path(75/3.6);double score=one.evolveDistance(model,10000,0,model.f_air);
  for(int i=0;i<100;i++)split.evolveDistance(model,100,0,model.f_air);
  check(Math.abs(fuel(one)-fuel(split))<0.00000001,"uniform segmentation preserves fuel");
  check(score>=10000,"normalized cost respects optimistic distance lower bound");
  check(model.thermalTimeWeight==0,"additional time weight is zero");
  KinematicPath curve=path(75/3.6);Field last=KinematicPath.class.getDeclaredField("lastSectionDistance");last.setAccessible(true);last.setDouble(curve,100.);
  double gentle=curve.thermalCurveSpeed(model,100.,30.),tight=curve.thermalCurveSpeed(model,10.,90.);
  check(gentle>50/3.6&&gentle<75/3.6,"wide curve keeps practical speed");
  last.setDouble(curve,10.);tight=curve.thermalCurveSpeed(model,10.,90.);
  check(tight<20/3.6,"tight curve requires slowdown");
  double[] x=new double[101], noisy=new double[101], linear=new double[101], hill=new double[101];
  for(int i=0;i<101;i++){x[i]=i*10.;noisy[i]=i==0||i==100?0:(i%2==0?1:-1);linear[i]=i;hill[i]=100-Math.abs(i-50)*2;}
  double[] smooth=ThermalGeometry.smooth(x,noisy,40), smoothLinear=ThermalGeometry.smooth(x,linear,40), smoothHill=ThermalGeometry.smooth(x,hill,40);
  double rawUp=0, filteredUp=0;
  for(int i=1;i<101;i++){rawUp+=Math.max(0,noisy[i]-noisy[i-1]);filteredUp+=Math.max(0,smooth[i]-smooth[i-1]);}
  check(filteredUp<rawUp*.35,"spatial filter removes artificial alternating ascent");
  for(int i=0;i<101;i++)checkQuiet(Math.abs(smoothLinear[i]-linear[i])<1e-10,"linear grade retained");
  check(true,"spatial filter preserves every sample of constant real slope");
  check(smoothHill[50]>=96&&smoothHill[50]<=100,"broad real hill preserved within4m in this synthetic case");
  check(smooth[0]==noisy[0]&&smooth[100]==noisy[100],"junction heights and net elevation change preserved");
  double[] reverse=new double[101];for(int i=0;i<101;i++)reverse[i]=noisy[100-i];
  reverse=ThermalGeometry.smooth(x,reverse,40);
  for(int i=0;i<101;i++)checkQuiet(Math.abs(reverse[i]-smooth[100-i])<1e-10,"reverse filter symmetry");
  check(true,"altitude filtering independent of travel direction");
  double[] cap={20,20,0};ThermalGeometry.brakingEnvelope(new double[]{0,100,200},cap,.5);
  check(Math.abs(cap[1]-10)<1e-10&&Math.abs(cap[0]-Math.sqrt(200))<1e-10,"backward speed envelope propagates known stop");
  Field end=KinematicPath.class.getDeclaredField("sectionEndSpeed");end.setAccessible(true);
  KinematicPath anticipated=path(75/3.6), naive=path(75/3.6);end.setDouble(anticipated,10.);
  anticipated.evolveDistance(model,400,0,model.f_air);naive.evolveDistance(model,400,0,model.f_air);
  check(fuel(anticipated)<fuel(naive),"anticipation saves powered driving before same known slowdown");
  check(Math.abs(Math.sqrt(2*e.getDouble(anticipated)/model.totalweight)-10)<1e-8,"anticipated slowdown reaches target speed");
  KinematicPath shortStop=path(0);end.setDouble(shortStop,0.);
  check(shortStop.evolveDistance(model,1,0,model.f_air)>0&&e.getDouble(shortStop)==0,"short section between stops remains traversable");
  int[] local=way.createNewLookupData();way.addLookupValue("highway","unclassified",local);way.addLookupValue("maxspeed","50",local);way.addLookupValue("surface","asphalt",local);way.evaluate(false,way.encode(local));
  RoutingContext rc=new RoutingContext();rc.pm=model;rc.expctxWay=way;rc.expctxNode=node;
  model.thermalLocalPreference=0;KinematicPath preferredOff=path(50/3.6);
  double off=preferredOff.processWaySection(rc,1000,0,100,0,1,true,0,20);
  model.thermalLocalPreference=1;KinematicPath preferredOn=path(50/3.6);
  double on=preferredOn.processWaySection(rc,1000,0,100,0,1,true,0,20);
  check(on>off&&Math.abs(fuel(preferredOn)-fuel(preferredOff))<1e-10,"road preference changes score without inflating reported fuel");
  int[] rough=way.createNewLookupData();way.addLookupValue("highway","track",rough);way.addLookupValue("motorcar","yes",rough);way.evaluate(false,way.encode(rough));
  check(path(0).evolveDistance(model,100,0,model.f_air)<0,"track excluded even with explicit motorcar access");
  int[] poor=way.createNewLookupData();way.addLookupValue("highway","unclassified",poor);way.addLookupValue("smoothness","horrible",poor);way.evaluate(false,way.encode(poor));
  check(path(0).evolveDistance(model,100,0,model.f_air)<0,"known unsuitable surface quality excluded");
  int[] stop=node.createNewLookupData();node.addLookupValue("highway","stop",stop);node.evaluate(false,node.encode(stop));
  check(model.getNodeMaxspeed()==0,"mapped stop requires full stop");
  check(Math.abs(model.getThermalWait()-2)<1e-8,"mapped stop has expected two-second wait");
  way.evaluate(false,way.encode(local));way.evaluate(false,way.encode(tags));way.evaluate(false,way.encode(local));
  check(Math.abs(model.getThermalPreference()-.003)<1e-8,"cached road evaluation retains correct local preference");
  int[] signal=node.createNewLookupData();node.addLookupValue("highway","traffic_signals",signal);node.evaluate(false,node.encode(signal));node.evaluate(false,node.encode(stop));node.evaluate(false,node.encode(signal));
  check(Math.abs(model.getThermalWait()-15)<1e-8,"cached node evaluation retains correct signal wait");
  int[] forbidden=way.createNewLookupData();way.addLookupValue("highway","motorway",forbidden);way.evaluate(false,way.encode(forbidden));
  check(path(0).evolveDistance(model,100,0,model.f_air)<0,"strict forbidden road cannot be simulated");
  System.out.println("VALUES flat="+flatFuel+" uphill="+upFuel+" downhill="+downFuel+" continuous="+fuel(continuous)+" stops="+fuel(stops)+" efficiency="+model.thermalEfficiency);
  System.out.println("REFINEMENT noisy_ascent="+rawUp+" filtered_ascent="+filteredUp+" broad_hill_peak="+smoothHill[50]+" anticipation_fuel="+fuel(anticipated)+" naive_fuel="+fuel(naive));
 }
 static void checkQuiet(boolean condition,String label){if(!condition)throw new AssertionError(label);}
}
