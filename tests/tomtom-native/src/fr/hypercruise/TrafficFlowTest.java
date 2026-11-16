package fr.hypercruise;
import org.json.*;import java.net.*;import java.io.*;import java.util.concurrent.atomic.*;
public class TrafficFlowTest{
 static AtomicInteger calls=new AtomicInteger();static volatile int code=200;static volatile boolean invalid=false;static int tests=0;
 static void ok(boolean b){tests++;if(!b)throw new AssertionError("flow check "+tests);}
 static JSONObject input(int n)throws Exception{JSONArray a=new JSONArray();for(int i=0;i<n;i++)a.put(new JSONObject().put("lat",43.0+i*.01).put("lon",1.0));return new JSONObject().put("points",a);}
 public static void main(String[] args)throws Exception{
  URL.setURLStreamHandlerFactory(protocol->protocol.equals("https")?new URLStreamHandler(){protected URLConnection openConnection(URL u){ok(u.getHost().equals("api.tomtom.com"));ok(u.getPath().equals("/traffic/services/4/flowSegmentData/absolute/18/json"));return new HttpURLConnection(u){public void connect(){}public void disconnect(){}public boolean usingProxy(){return false;}public int getResponseCode(){calls.incrementAndGet();return code;}public InputStream getInputStream(){String body=invalid?"{}":"{\"flowSegmentData\":{\"currentSpeed\":10,\"freeFlowSpeed\":80,\"confidence\":0.95,\"roadClosure\":false,\"coordinates\":{\"coordinate\":[{\"latitude\":43.0,\"longitude\":1.0},{\"latitude\":43.01,\"longitude\":1.0}]}}}";return new ByteArrayInputStream(body.getBytes(java.nio.charset.StandardCharsets.UTF_8));}};}}:null);
  final String[] key={"test-fixture-key"};TrafficFlow f=new TrafficFlow(()->key[0]);JSONObject first=f.load(input(1));ok(first.getJSONArray("features").length()==1);ok(calls.get()==1);ok(!first.toString().contains(key[0]));f.load(input(1));ok(calls.get()==1);
  int before=calls.get();try{f.load(input(13));throw new AssertionError();}catch(IOException expected){}ok(calls.get()==before);
  try{f.load(new JSONObject().put("points",new JSONArray().put(new JSONObject().put("lat",90).put("lon",1))));throw new AssertionError();}catch(IOException expected){}ok(calls.get()==before);
  key[0]="";ok(f.load(input(1)).getString("status").equals("disabled"));ok(calls.get()==before);key[0]="second-fixture";f.load(input(1));ok(calls.get()==before+1);
  code=403;f=new TrafficFlow(()->key[0]);ok(f.load(input(1)).getJSONArray("features").length()==0);before=calls.get();f.load(input(2));ok(calls.get()==before);code=200;key[0]="third-fixture";ok(f.load(input(1)).getJSONArray("features").length()==1);
  f=new TrafficFlow(()->key[0]);invalid=true;ok(f.load(input(1)).getJSONArray("features").length()==0);invalid=false;
  f=new TrafficFlow(()->key[0]);for(int i=0;i<3;i++){JSONArray points=new JSONArray();for(int j=0;j<12;j++)points.put(new JSONObject().put("lat",44.0+(i*12+j)*.01).put("lon",2.0));f.load(new JSONObject().put("points",points));}ok(f.load(input(1)).getLong("networkCalls")==24);
  System.out.println("PASS "+tests+" native route-flow checks: fixed HTTPS, response parsing, cache, validation, disabled credential, key rotation, auth backoff, malformed JSON and 24/5min limit.");
 }
}
