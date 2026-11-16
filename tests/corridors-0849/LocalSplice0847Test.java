import fr.hypercruise.LocalSplice;
import btools.router.*;
import java.util.*;
public class LocalSplice0847Test {
 static OsmTrack track(int... ids){OsmTrack t=new OsmTrack();for(int id:ids)t.nodes.add(OsmPathElement.create(180000000+id*1000,133000000,(short)100,null));return t;}
 static List<Long> ids(OsmTrack t){List<Long> out=new ArrayList<>();for(OsmPathElement n:t.nodes)out.add(n.getIdFromPos());return out;}
 static void reject(OsmTrack ref,OsmTrack alt){try{LocalSplice.join(ref,alt,1,5);throw new AssertionError("Invalid join accepted");}catch(IllegalArgumentException expected){}}
 public static void main(String[] args){
  OsmTrack ref=track(0,1,2,3,4,5,6,7),alt=track(1,2,8,9,5,6);
  if(!ids(LocalSplice.join(ref,alt,1,5)).equals(ids(track(0,1,2,8,9,5,6,7))))throw new AssertionError("Wrong splice");
  reject(ref,track(2,1,8,9,6,5)); // same places, wrong directed edges
  reject(ref,track(1,8,9,6)); // shared nodes without shared directed edges
  reject(ref,track(11,12,8,9,15,16)); // nearby positions are not graph joins
  reject(ref,track(1,2,0,9,5,6)); // repeated node crossing preserved prefix
  if(LocalSplice.at(ref,0)!=1)throw new AssertionError("Interval lookup");
  System.out.println("LocalSplice: 6 checks passed");
 }
}
