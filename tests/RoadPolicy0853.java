package btools.router;
import btools.expressions.*;import java.io.*;import java.util.*;
public class RoadPolicy0853{
 static double[] value(String dir,String profile,String tags){BExpressionMetaData m=new BExpressionMetaData();BExpressionContextWay w=new BExpressionContextWay(m);BExpressionContextNode n=new BExpressionContextNode(m);m.readMetaData(new File(dir,"lookups.dat"));Map<String,String> p=new HashMap<>();p.put("vmax","130");w.parseFile(new File(dir,profile+".brf"),"global",p);n.setForeignContext(w);n.parseFile(new File(dir,profile+".brf"),"global",p);KinematicModel k=new KinematicModel();k.init(w,n,p);int[] d=w.createNewLookupData();for(String tag:tags.split(" ")){String[] a=tag.split("=",2);w.addLookupValue(a[0],a[1],d);}w.evaluate(false,w.encode(d));return new double[]{k.getRoadPenalty(),k.getThermalPreference(),w.getMaxspeed()};}
 public static void main(String[] args){for(String profile:new String[]{"hypercruise-306-thermal","hypercruise-reference-temps"}){
 double[] t=value(args[0],profile,"highway=tertiary surface=asphalt"),g=value(args[0],profile,"highway=unclassified surface=asphalt lanes=2"),s=value(args[0],profile,"highway=unclassified surface=asphalt"),n=value(args[0],profile,"highway=tertiary lanes=1"),v=value(args[0],profile,"highway=service"),r=value(args[0],profile,"highway=tertiary smoothness=bad"),o=value(args[0],profile,"highway=tertiary lanes=1 oneway=yes");
 if(t[0]!=0||g[0]!=0||s[0]>=v[0]||n[0]<=t[0]||r[0]<=t[0]||o[0]!=0||g[1]>=s[1]||s[1]>=v[1])throw new AssertionError("Comfort hierarchy "+profile);
 for(String tags:new String[]{"highway=unclassified lanes=2","highway=service","highway=residential","highway=tertiary"})if(value(args[0],profile,tags)[2]<=0)throw new AssertionError("Access must remain possible");
 if(value(args[0],profile,"highway=path motorcar=yes")[2]!=0)throw new AssertionError("Path excluded");System.out.println("PASS graded preferences and legal access: "+profile);
 }}}
