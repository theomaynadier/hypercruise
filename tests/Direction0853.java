import fr.hypercruise.LocalRouter;import java.io.*;import java.util.*;import org.json.*;
public class Direction0853{
 static double bearing(JSONArray a,JSONArray b)throws Exception {double la=Math.toRadians(a.getDouble(1)),lb=Math.toRadians(b.getDouble(1)),dl=Math.toRadians(b.getDouble(0)-a.getDouble(0));return (Math.toDegrees(Math.atan2(Math.sin(dl)*Math.cos(lb),Math.cos(la)*Math.sin(lb)-Math.sin(la)*Math.cos(lb)*Math.cos(dl)))+360)%360;}
 public static void main(String[] args)throws Exception {
 for(String[] road:new String[][]{{"-.358284,43.298938","6","186"},{"-.3522115,43.303947","356","176"}})for(int i=1;i<3;i++){
 Map<String,String> p=new HashMap<>();p.put("vmax","130");p.put("lab_start_direction",road[i]);LocalRouter.Result r=LocalRouter.run(new File(args[0]),new File("app/assets/routing"),"hypercruise-reference-temps",road[0]+"|-.33,43.325",p,null,15000,96);
 JSONArray c=new JSONObject(r.json).getJSONArray("features").getJSONObject(0).getJSONObject("geometry").getJSONArray("coordinates");double actual=bearing(c.getJSONArray(0),c.getJSONArray(1)),expected=Double.parseDouble(road[i]),delta=Math.abs((actual-expected+540)%360-180);if(delta>70)throw new AssertionError("Wrong start direction "+expected+" / "+actual);System.out.println("PASS real two-way road: requested "+expected+", initial direction "+actual);
 }}
}
