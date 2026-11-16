package btools.router;
import btools.expressions.*;
import java.io.*;
import java.util.*;
public class ReflectionModel0826 {
 public static void main(String[] args){
  BExpressionMetaData m=new BExpressionMetaData();BExpressionContextWay w=new BExpressionContextWay(m);BExpressionContextNode n=new BExpressionContextNode(m);
  m.readMetaData(new File(args[0],"lookups.dat"));Map<String,String> p=new HashMap<>();p.put("vmax","130");
  w.parseFile(new File(args[0],"hypercruise-306-thermal.brf"),"global",p);n.setForeignContext(w);n.parseFile(new File(args[0],"hypercruise-306-thermal.brf"),"global",p);
  RoutingContext rc=new RoutingContext();rc.expctxWay=w;rc.expctxNode=n;rc.keyValues=p;rc.readGlobalConfig();
  if(!(rc.pm instanceof KinematicModel))throw new AssertionError("BRF reflection model lost");
  System.out.println("PASS reflective BRF model construction and initialization");
 }
}
