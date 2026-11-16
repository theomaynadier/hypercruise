import fr.hypercruise.LocalRouter;
import java.io.File;import java.util.*;import org.json.*;
public class MainAxes0868Test {
 public static void main(String[] a)throws Exception{
  File maps=new File(a[0]),profiles=new File(a[1]);Map<String,String> p=new HashMap<>();
  double mass=1300,v=75/3.6,eff=(mass*9.81*.012+.39*v*v+700/v)*100000/(3.5*36e6);
  p.put("totalweight","1300");p.put("f_roll",String.valueOf(mass*9.81*.012));p.put("thermal_efficiency",String.valueOf(eff));p.put("lab_driving_policy","1");p.put("vmax","130");p.put("avoid_toll","1");p.put("avoid_motorways","0");p.put("thermal_local_preference","1");p.put("thermal_time_lph","3");p.put("prefer_main_axes","1");p.put("force_main_axes","0");p.put("pass1coefficient","5");p.put("pass2coefficient","-1");
  String points="-0.700294,43.463016|-0.859081,43.506944";
  LocalRouter.Result raw=LocalRouter.run(maps,profiles,"hypercruise-306-thermal",points,p,null,15000,96);
  p.put("thermal_local_preference","0");p.put("thermal_time_lph","0");
  LocalRouter.Result off=LocalRouter.run(maps,profiles,"hypercruise-306-thermal",points,p,raw.raw,5000,96);
  p.put("force_main_axes","1");
  LocalRouter.Result on=LocalRouter.run(maps,profiles,"hypercruise-306-thermal",points,p,raw.raw,5000,96);
  JSONObject x=new JSONObject(off.json).getJSONArray("features").getJSONObject(0),y=new JSONObject(on.json).getJSONArray("features").getJSONObject(0),xp=x.getJSONObject("properties"),yp=y.getJSONObject("properties");
  if(!x.getJSONObject("geometry").toString().equals(y.getJSONObject("geometry").toString()))throw new AssertionError("Fixed geometry changed");
  for(String key:new String[]{"total-energy","total-time","track-length"})if(!xp.get(key).toString().equals(yp.get(key).toString()))throw new AssertionError("Preference entered physical output: "+key);
  System.out.println("PASS native fixed replay: main-axis preference does not inflate liters, ETA or distance on identical geometry; energy="+xp.get("total-energy")+" time="+xp.get("total-time"));
 }
}
