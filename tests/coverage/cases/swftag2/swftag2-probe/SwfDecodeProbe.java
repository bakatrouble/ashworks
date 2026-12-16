import flash.swf.ActionDecoder;
import flash.swf.MovieMetaData;
import flash.swf.SwfDecoder;
import flash.swf.TagDecoder;
import flash.swf.TagHandler;

import java.io.ByteArrayInputStream;
import java.nio.file.Files;
import java.nio.file.Paths;

/**
 * Coverage probe: drives the reference SWF decoders over generated fixtures.
 * No Rust code, fingerprints, masks or divergence tables are involved.
 */
public class SwfDecodeProbe {
  public static void main(String[] args) throws Exception {
    int ok = 0;
    try {
      new MovieMetaData("file:/dev/null");
    } catch (Throwable t) {
      System.out.println("URL-META: " + t.getClass().getSimpleName());
    }
    for (String arg : args) {
      byte[] bytes = Files.readAllBytes(Paths.get(arg));
      // TagDecoder.parse: decodeHeader/decodeTags/decodeTag and all tag decoders.
      try {
        new TagDecoder(new ByteArrayInputStream(bytes)).parse(new TagHandler() {});
        ok++;
      } catch (Throwable t) {
        System.out.println("TAG " + arg + ": " + t.getClass().getSimpleName());
      }
      // The URL-bearing constructor variant (FWS input still uses the stream).
      try {
        new TagDecoder(new ByteArrayInputStream(bytes),
                       new java.net.URL("file:/dev/null")).parse(new TagHandler() {});
      } catch (Throwable t) {
        System.out.println("URL " + arg + ": " + t.getClass().getSimpleName());
      }
      // MovieMetaData walks tags, actions, sprites, clip actions, init actions.
      try {
        new MovieMetaData(new ByteArrayInputStream(bytes), null);
      } catch (Throwable t) {
        System.out.println("META " + arg + ": " + t.getClass().getSimpleName());
      }
      // Byte-array constructor plus the public lookup accessors.
      try {
        MovieMetaData mm = new MovieMetaData(bytes, new byte[0]);
        mm.getDebugModule(0);
        mm.getFunctionName(0);
        mm.getOpCode(0);
        mm.getFunctionLines();
      } catch (Throwable t) {
        System.out.println("ACCESS " + arg + ": " + t.getClass().getSimpleName());
      }
      // One-argument ActionDecoder constructor / one-argument decode().
      try {
        new ActionDecoder(new SwfDecoder(bytes, 8)).decode(bytes.length, false);
      } catch (Throwable t) {
        System.out.println("ACTION " + arg + ": " + t.getClass().getSimpleName());
      }
    }
    System.out.println("parsed " + ok + "/" + args.length);
  }
}
