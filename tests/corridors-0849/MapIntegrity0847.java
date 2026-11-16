import java.io.File;
import btools.mapaccess.PhysicalFile;
public class MapIntegrity0847 {public static void main(String[] args)throws Exception{
 for(String path:args){File file=new File(path);if(PhysicalFile.checkVersionIntegrity(file)!=11)throw new Exception("Wrong graph version");PhysicalFile.checkFileIntegrity(file);System.out.println(file.getName()+": CRC and version valid");}
}}
