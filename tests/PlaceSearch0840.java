package fr.hypercruise;
import org.json.*;
import java.io.*;
import java.nio.file.*;
import java.util.*;
public final class PlaceSearch0840 {
 static int checks=0;static void ok(boolean v){checks++;if(!v)throw new AssertionError("check "+checks);}
 static JSONObject feature(String label,double lon,double lat)throws Exception{return new JSONObject().put("type","Feature").put("properties",new JSONObject().put("label",label)).put("geometry",new JSONObject().put("type","Point").put("coordinates",new JSONArray().put(lon).put(lat)));}
 static JSONObject data(JSONObject...f)throws Exception{JSONArray a=new JSONArray();for(JSONObject v:f)a.put(v);return new JSONObject().put("features",a);}
 public static void main(String[] args)throws Exception{
  List<String> calls=new ArrayList<>();JSONObject good=data(feature("Pau",-.37,43.29));
  PlaceSearch p=new PlaceSearch(u->{calls.add(u);return good;});
  ok(p.search(" Pau ").getJSONArray("features").length()==1);ok(calls.size()==1);ok(calls.get(0).startsWith("https://data.geopf.fr/"));
  calls.clear();p.search("Saint-Étienne & Paris");ok(calls.get(0).contains("Saint-%C3%89tienne+%26+Paris"));
  calls.clear();ok(p.search("x").getJSONArray("features").length()==0);ok(calls.isEmpty());
  try{p.search("x".repeat(201));throw new AssertionError();}catch(IOException expected){checks++;}
  calls.clear();PlaceSearch fallback=new PlaceSearch(u->{calls.add(u);if(calls.size()==1)throw new IOException("503");return good;});
  ok(fallback.search("Pau").getJSONArray("features").length()==1);ok(calls.size()==2);ok(calls.get(1).startsWith("https://photon.komoot.io/"));
  calls.clear();new PlaceSearch(u->{calls.add(u);return calls.size()==1?data():good;}).search("Berlin");ok(calls.size()==2);
  ok(new PlaceSearch(u->data()).search("Sans résultat").getJSONArray("features").length()==0);
  try{new PlaceSearch(u->{throw new IOException();}).search("Pau");throw new AssertionError();}catch(IOException expected){ok(expected.getMessage().contains("deux services"));}
  calls.clear();new PlaceSearch(u->{calls.add(u);return calls.size()==1?new JSONObject():good;}).search("Pau");ok(calls.size()==2);
  JSONObject malformed=feature("Invalid",181,43),line=feature("Line",0,0);line.getJSONObject("geometry").put("type","LineString");
  ok(new PlaceSearch(u->data(malformed,line,feature("Valid",2,48))).search("Paris").getJSONArray("features").length()==1);
  JSONObject[] many=new JSONObject[9];Arrays.fill(many,feature("Pau",0,43));ok(new PlaceSearch(u->data(many)).search("Pau").getJSONArray("features").length()==6);
  ok(p.search("Eu").getJSONArray("features").length()==1);
  System.out.println("PASS "+checks+" native lookup, fallback, validation, encoding and bounded result checks");
  if(args.length>0&&args[0].equals("live"))for(String town:new String[]{"Pau","Arcachon","Valdurenque"}){
   JSONObject result=new PlaceSearch().search(town);ok(result.getJSONArray("features").length()>0);
   Files.writeString(Path.of("evidence/search-0840/"+town+".json"),result.toString());System.out.println("LIVE PASS "+town);
  }
 }
}
