import flash.swf.TagDecoder;
import flash.swf.TagEncoder;
import java.io.FileInputStream;

public class EncProbe {
  public static void main(String[] args) throws Exception {
    TagEncoder enc = new TagEncoder();
    TagDecoder dec = new TagDecoder(new FileInputStream(args[0]));
    dec.parse(enc);                 // decode SWF -> TagEncoder (header + tags + finish)
    byte[] out = enc.toByteArray(); // force full encode / compression
    System.out.println("encoded " + out.length + " bytes");
  }
}
